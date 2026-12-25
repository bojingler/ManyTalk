"Allocation redelegation (spec §4.22, §4.21.4–4.21.9, §27.6.3; ADR-018 C.1–C.4, C.6, C.8, A9; the
§34.3 bullets of 'Recursive allocation delegation'): the holder of an allocation lease redelegates
it to its own structured children — a child it forks while the lease is selected receives its
default allocation lease beneath it, and AllocationRequest fromLease:named: names a further
descendant lease —, unless the owner made the lease nondelegable; each lease has its own
fresh-storage footprint, siblings and ancestors are excluded from it, a returning lease
consolidates into its issuer's and only the outermost return gives the destination owner the
surviving graph back, without changing an object's identity or ownership. Redelegation has no
depth bound (the revision of 2026-10-19 withdrew F-34.3-140, F-34.3-141, F-34.3-158 and
F-34.3-159).

- F-34.3-208, F-34.3-209, F-34.3-206: a nondelegable lease refuses a descendant request before
  acceptance and gives the children forked while it is selected private allocation; a delegable
  one gives them default allocation leases beneath it, which its return waits for.
- F-34.3-160, F-34.3-161: a lease never reaches a descendant, captured, as input or inside a
  request; a failed compound acceptance establishes no descendant authority.
- F-34.3-162, F-34.3-164, F-34.3-166, F-34.3-167: no access to ancestor or borrowed storage
  without a grant; consolidation keeps identity; results are consumed only after settlement;
  ordinary failure keeps valid partial mutations.
- Interleavings, one method per order: F-34.3-163 siblingReadsDescendantFreshNode, F-34.3-165
  ownerExcludedUntilOutermostReturn, F-34.3-170 cancelTreeWhileDescendantsHold; their scripts
  bind the runtime-internal #leaseReturned of one role's first return
  (checkpoint:for:occurrence:, ADR-018 I).
- F-34.3-171, F-34.3-172: one quota for the whole lease tree; whole-region grants and sealing keep
  excluding growth at every level.

The builders run in class-side methods, so a child captures only the logs and the storage its plan
lends it. Written by WS-D4 (round 1, ADR-018 N) as skeletons; every test runs since WS-F3.6's
plans in structured operations, over WS-A8's redelegation, quotas and temporary footprints and
WS-A6's grants; slice A9 removed the depth."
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
ConformanceRedelegationTest class >> passLeaseFrom: growth log: aLog [
	"F-34.3-160's holder tries to hand its own lease to a descendant in every way a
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
				lease isDelegable ]
			under: request.
		scope join.
		ConformanceAllocationCase logEntry: own value in: aLog.
		#passed ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> failCompoundFrom: growth log: aLog [
	"F-34.3-161's holder offers a slot of its fresh node with descendant requests: a plan with one
	request into a region the holder does not own, and one with a repeated name, establish
	nothing; without the faulty request the plan is accepted whole."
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
							AllocationRequest into: growth destination named: #right }) ])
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
	"F-34.3-162's builder, holding growth and an exclusive borrow of anArray's slot 1:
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
	"F-34.3-163's builder: a first descendant installs its fresh node in the holder's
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
	"F-34.3-164's builder: a descendant installs a fresh node in the holder slot it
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
	"F-34.3-165's root, holding an exclusive borrow of anArray's slot 1 and a lease: a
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
	"F-34.3-166's builder: a descendant's result is observed once the descendant has settled —
	before the scope's join, the request waiting for it —, its lease returned first; the builder
	reaches the answered node at once, as it reaches a collection's results."
	^ TaskScope run: [ :scope |
		| pending node nodes |
		pending := scope
			fork: [ :authority |
				| own |
				own := authority allocationNamed: #growth.
				[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
				own allocateDuring: [ ConformanceGraphNode payload: #late ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		ConformanceAllocationCase logEntry: pending isSettled in: aLog.
		aFlag at: 1 put: 1.
		node := pending value.
		Checkpoint reach: #parentConsumes.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: #consumed ]) in: aLog.
		ConformanceAllocationCase logEntry: pending outcome isSucceeded in: aLog.
		nodes := (1 to: 3)
			parallelCollect: [ :i :authority | (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: i ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		ConformanceAllocationCase logEntry: (nodes collect: [ :each | each payload ]) asArray = #(1 2 3) asArray in: aLog.
		scope join.
		#consumed ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> failAfterInstallingFrom: growth log: aLog [
	"F-34.3-167's builder: a descendant installs its fresh node in the holder slot it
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
	"F-34.3-170's root (an exclusive borrow of anArray's slot 1): install its fresh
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
	"F-34.3-170's child: install its fresh node in its parent's link slot and grow the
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
	"F-34.3-170's grandchild: install its fresh node and hold its leases until it is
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
	first never parks it here, and the test times out. The second look at the two is repeated
	too: a parked process may be awake for nothing during one (ADR-011 B.2)."
	| before var tries |
	Processor activeProcess name: 'watcher170'.
	Checkpoint await: #grandchildHolding.
	before := RuntimeDiagnostics ledgerCounts at: 11.
	[ (self isProcess: 'grandchild170' waitingOn: #checkpoint)
		and: [ (self isProcess: 'child170' waitingOn: #scope)
		and: [ self isProcess: 'root170' waitingOn: #scope ] ] ] whileFalse: [ Processor yield ].
	ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
	tries := 0.
	[ ((self isProcess: 'child170' waitingOn: #scope) and: [ self isProcess: 'root170' waitingOn: #scope ])
		or: [ tries >= 10000 ] ] whileFalse: [
			tries := tries + 1.
			Processor yield ].
	ConformanceAllocationCase logEntry: tries < 10000 in: aLog.
	Checkpoint reach: #watcherChecked.
	Checkpoint reach: #watcherSawReturn.
	ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) < before in: aLog.
	^ #watched
]

{ #category : #builders }
ConformanceRedelegationTest class >> shareQuotaFrom: growth log: aLog [
	"F-34.3-171's holder of a quoted lease: two descendants, one after the other,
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
	"F-34.3-172's holder: a descendant allocates under its own lease and holds it until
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
ConformanceRedelegationTest >> testCopiedSourceLeasesStayUnusableByDescendants [
	<conforms: 'F-34.3-160'>
	| region log |
	"§34.3 'copied source leases remaining unusable by descendants'; §4.21.4: retaining or copying
	the ancestor's lease never permits a descendant to select it; §4.22.3: only the issuing
	lease's designated execution may redelegate through it; §7.5 and §6.8.7: a lease is usable
	only by its designated execution; §4.21.7: no owner-bound capability disguised as data (ADR-018
	A.2 holder-bound handles, B.4 step 5, C.2). A child holding a lease tries to pass the
	lease itself to a descendant — captured by the fork block, as the input of a collection,
	inside a fromLease: request captured by a block — and to store it in its fresh node: each is
	refused with BoundaryViolation before acceptance or before the store, no block runs and the
	live leases are as before; the request used by its creator is accepted, and the descendant
	allocates under a lease of its own, delegable in turn."
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest passLeaseFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation #BoundaryViolation true true) asArray
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testFailedCompoundAcceptanceEstablishesNoDescendantAuthority [
	<conforms: 'F-34.3-161'>
	| region log |
	"§34.3 'compound acceptance failure establishing no partial descendant authority'; §4.22.4:
	descendant leases are accepted atomically with every other grant of the plan, and a failure
	before acceptance establishes no descendant lease and no child; §4.15.3, §4.21.3 (ADR-018 B.3,
	C.1: names are unique within a plan). A child holding a lease offers a temporary slot of its
	fresh node with two requests, one into the owner's region, which the child does not own:
	OwnershipError, the block does not run, no lease is established and the child still writes
	the slot it offered; with two requests of one name the plan is
	InvalidArgument, with the same absence of effect; without the faulty request the plan is
	accepted whole and the descendant holds two leases, its borrow and its allocation lease."
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest failCompoundFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(#OwnershipError true #ok #InvalidArgument true 2 #lent) asArray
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
	of its region with a lease. The child installs, in a holder node of its fresh
	storage, references to a fresh node of its own and to the owner's Array, and lends only the
	holder's children and link slots, read-only, to a descendant with a lease of its own: the
	descendant reads both references but faults on the child's node (read and write), on the
	Array's slot 1 (the child's borrow) and slot 2 (a pre-existing member) and on the holder's
	payload, and reaches its own fresh node. A second descendant, lent the child node's payload
	slot, writes it and still faults on the node's other slots; the child then reads what it wrote."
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
				allocating: { AllocationRequest into: region named: #growth }).
		scope join ].
	self
		assert: #(#OwnershipError #OwnershipError #OwnershipError #OwnershipError #OwnershipError #ok #ok #OwnershipError #granted) asArray
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testSiblingReadsDescendantFreshNode [
	<conforms: 'F-34.3-163'>
	| region log script |
	"§34.3 'siblings remaining excluded from one another's fresh footprints'; §4.22.5: allocations
	through a descendant lease are accessible only under its fresh-storage grant, not to siblings
	sharing its owner or ancestor lease; §4.21.5, §4.21.7 (ADR-018 B.4 step 2, C.1: distinct fresh
	subdivisions). Order siblingReadsDescendantFreshNode: a builder lends the link slot of
	a holder node to a first descendant, which installs its fresh node there, returns that borrow
	explicitly (its first #leaseReturned) and holds its allocation lease. Only then does the
	builder lend the slot read-only to a second descendant: it reads the installed reference, faults
	on the node (read and write) and allocates under its own lease. Released, the first descendant
	reaches its node; after both returned, the builder reaches the consolidated node."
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
				under: (AllocationRequest into: region named: #growth).
			scope join ] ].
	self assert: #(true #OwnershipError #OwnershipError #ok #ok #first) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testDescendantReturnConsolidatesWithoutChangingIdentity [
	<conforms: 'F-34.3-164'>
	| region log result entries |
	"§34.3 'descendant return consolidating authority without changing ownership or identity';
	§4.22.6: a returning descendant lease consolidates authority over its surviving fresh
	allocations into the live issuing lease, without changing ownership, region membership or
	identity; §4.21.9 (ADR-018 C.4: the fresh subdivision already hangs under the issuer's, nothing
	is relabelled). A descendant of a builder installs a fresh node in the builder's
	holder slot it borrows and answers it. After its return the builder holds the very same object
	— the answered result is the installed reference, its identity hash unchanged, the destination
	region the same — and reads and writes it; after the builder's own return the owner reaches it
	with the same identity hash and the contents both wrote."
	region := OwnedRegion create.
	log := self newLog.
	result := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | ConformanceRedelegationTest consolidateFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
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
	lease; a descendant builds a node, which consolidates into the root's lease when it
	returns; the root installs it in the owner's slot and returns that borrow (its first
	#leaseReturned). The owner then reads the slot — its own again — but faults on the node, read
	and write, while the root still holds — AccessSuspended: the owner's authority is present and
	the root's live lease suspends it (ADR-019 I.1) —; released, the root returns its lease with
	its settlement, and the owner reaches the node."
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
					allocating: { AllocationRequest into: region named: #growth }).
			Checkpoint reach: #ownerProbes.
			self log: (self class faultOf: [ (existing at: 1) payload ]) in: log.
			self log: (self class faultOf: [ (existing at: 1) payload: #owner ]) in: log.
			Checkpoint reach: #ownerProbed.
			scope join ].
		self log: (existing at: 1) payload in: log.
		(existing at: 1) payload: #owner.
		self log: (existing at: 1) payload in: log ].
	self assert: #(#AccessSuspended #AccessSuspended #descendant #owner) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testParentConsumesResultsOnlyAfterSettlement [
	<conforms: 'F-34.3-166'>
	| region log flag trace |
	"§34.3 'parent result consumption waiting for settlement and outcome establishment'; §4.22.7:
	result delivery must not precede the required authority transition, and result handles do not
	extend a lease's lifetime; §10.3, §11.4 (ADR-018 C.4, D.3: authority returns before the outcome
	becomes visible; E.7 as amended: a result request waits for its fork's settlement). A builder
	forks a descendant that waits on a flag: its ScopedResult has not settled while it runs.
	Released, the builder asks for the result before its scope's join: the request waits until the
	descendant has settled, its lease returned (#leaseReturned passes before the builder's
	#parentConsumes), and the builder writes the answered node at once, the outcome succeeded; the
	nodes of a parallelCollect: under fromLease: are reachable as soon as it answers."
	region := OwnedRegion create.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest consumeAfterSettlementFrom: (authority allocationNamed: #growth) flag: flag log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	trace := RuntimeDiagnostics checkpointTrace.
	self assert: #(false #ok true true) asArray equals: (self entriesOf: log).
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
	installs a fresh node in the holder slot it borrows and then signals an Error. The
	builder's join signals a ScopeFailure with one child failure, which it catches, and the
	descendant's ScopedResult signals NoResult (failed); the installed node is still in the slot,
	readable and writable by the builder once consolidated, and reaches the owner with its
	contents."
	region := OwnedRegion create.
	log := self newLog.
	result := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | ConformanceRedelegationTest failAfterInstallingFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		builder value ].
	self assert: #(1 true #installedBeforeFailure) asArray equals: (self entriesOf: log).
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
	owner lends a root child one slot of its Array with a lease; the root installs its
	node there and returns that borrow, then grows a child, which grows a grandchild, each under
	fromLease: and linking its node into its parent's. The owner finds the root's node faulting
	(AccessSuspended, its authority suspended by the root's live lease; ADR-019 I.1) and its body
	fails: the scope cancels the root and the cancellation travels down; the script holds
	the grandchild in its cleanup while a watcher sees no lease returned and the child and the root
	waiting in their joins. Released, the grandchild returns first (the watcher's bound
	#leaseReturned), then the child, then the root — their cleanups and #leaseReturned passes
	interleave in that order in the trace —; the owner's ScopeFailure carries its own error and no
	child failure, and only then does it reach the root, child and grandchild nodes."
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
						allocating: { AllocationRequest into: region named: #growth }).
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
	self assert: #(#AccessSuspended true true true #root #child #grandchild) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testQuotaIsSharedByTheWholeLeaseTree [
	<conforms: 'F-34.3-171'>
	| region log |
	"§34.3 'quota accounting not being multiplied by redelegation'; §4.22.2: a selected resource
	limit follows its aggregate accounting protocol and redelegation must not multiply an
	ancestor's quota by copying it to each descendant; §27.6.3 (ADR-018 C.6: withQuota: on the
	owner's request, one counter in the root lease, exhaustion a catchable ResourceExhausted). The
	owner grants a child a lease with a quota of 1000 words. A first descendant
	allocates an Array of 600 slots; a second one, asking for as much, is refused with
	ResourceExhausted and survives it, as does the holder's own request of 600; a request of 100
	still fits, so a refused allocation charged nothing."
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest shareQuotaFrom: (authority allocationNamed: #growth) log: log ]
			under: ((AllocationRequest into: region named: #growth) withQuota: 1000).
		scope join ].
	self assert: #(#ok #ResourceExhausted #ResourceExhausted #ok) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testWholeRegionGrantsExcludeLeasesAtEveryLevel [
	<conforms: 'F-34.3-172'>
	| region whole log flag grow |
	"§34.3 'whole-region grants and sealing restrictions remaining effective'; §4.22.10:
	redelegation cannot evade an incompatible whole-region grant; §4.21.6: a read-only grant whose
	contract prohibits membership growth cannot coexist with it (ADR-018 B.3, C.1). While a child
	holds a read-only borrow of the region's whole footprint, a fork with a lease into the region
	is refused with BorrowConflict and its block never runs. Once that borrow has
	returned the lease is accepted and its holder's descendant allocates under a descendant lease;
	while that tree holds, read-only and exclusive borrows of the whole region are refused with
	BorrowConflict; after the tree has returned a read-only borrow is accepted."
	region := OwnedRegion create.
	whole := region control wholeRegionFootprint.
	log := self newLog.
	flag := self newFlag.
	grow := AllocationRequest into: region named: #growth.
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
	self assert: #(#BorrowConflict #treeHolding #BorrowConflict #BorrowConflict #readAfterwards) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testSealingAndLeasesExcludeEachOther [
	<conforms: 'F-34.3-172'>
	<conforms: 'F-34.3-269'>
	| region sealed unit log flag |
	"§34.3 'whole-region grants and sealing restrictions remaining effective'; §4.22.10: no
	redelegation allocates into a sealed region or defines a transfer unit; §4.21.2: the
	destination must be unsealed; §4.17.1 (ADR-018 C.1, C.8: TransferUnit define: fails with
	BorrowConflict while an allocation lease covers the storage). An allocation request into a
	region sealed by a transfer unit is refused at acceptance (RegionSealed) and no child runs, and
	the owner's own allocation into it is refused under the binding. While a lease tree holds
	the other region, sealing it is refused with BorrowConflict; once the tree has returned the
	region seals."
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
			under: (AllocationRequest into: region named: #growth).
		self waitUntil: [ (self entriesOf: log) includes: #treeHolding ].
		self log: (self class faultOf: [ TransferUnit define: region ]) in: log.
		flag at: 1 put: 2.
		scope join ].
	self log: (self class faultOf: [ TransferUnit define: region ]) in: log.
	self assert: #(#RegionSealed #RegionSealed #treeHolding #BorrowConflict #ok) asArray equals: (self entriesOf: log).
	self assert: region isSealed.
	unit unseal.
	self deny: sealed isSealed
]

{ #category : #builders }
ConformanceRedelegationTest class >> refuseRedelegationFrom: growth log: aLog [
	"F-34.3-208's holder of a nondelegable lease: every descendant request through it is refused
	before acceptance and nothing else changes; the holder still allocates under its lease."
	| before |
	ConformanceAllocationCase logEntry: growth isDelegable in: aLog.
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
		ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) = before in: aLog.
		scope join.
		ConformanceAllocationCase logEntry: earlier value in: aLog.
		ConformanceAllocationCase logEntry: growth isReturned in: aLog.
		growth allocateDuring: [ ConformanceGraphNode payload: #stillAllocating ].
		ConformanceAllocationCase logEntry: #allocated in: aLog.
		#refused ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> forkWhileSelecting: growth log: aLog [
	"F-34.3-209 and F-34.3-206's holder: one child forked while growth is selected, one outside it,
	each answering a fresh node with a children Array; the first logs whether it has a default
	lease (#ok, or #OwnershipError where it allocates privately, §4.21.4). Answers the two nodes, or the tag of the first failure when a child cannot hand its
	node over."
	^ TaskScope run: [ :scope |
		| inside outside |
		inside := growth allocateDuring: [
			scope fork: [
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [ AllocationDomain defaultLease ])
					in: aLog.
				ConformanceGraphNode payload: #inside children: 1 ] ].
		outside := scope fork: [ ConformanceGraphNode payload: #outside children: 1 ].
		[ scope join. { inside value. outside value } ]
			on: ScopeFailure
			do: [ :failure | failure return: failure failures first tag ] ]
]

{ #category : #builders }
ConformanceRedelegationTest class >> returnWhileDescendantsLive: growth log: aLog [
	"F-34.3-209's holder returns growth explicitly while a child it forked under it still runs:
	the return waits until the child has settled."
	^ TaskScope run: [ :scope |
		growth allocateDuring: [
			scope fork: [
				ConformanceGraphNode payload: #beneath.
				1 to: 50 do: [ :i | Processor yield ].
				ConformanceAllocationCase logEntry: #childDone in: aLog ] ].
		growth return.
		ConformanceAllocationCase logEntry: #returned in: aLog.
		ConformanceAllocationCase logEntry: growth isReturned in: aLog.
		scope join.
		#done ]
]

{ #category : #tests }
ConformanceRedelegationTest >> testNondelegableLeaseRejectsDescendantRequests [
	<conforms: 'F-34.3-208'>
	| region log |
	"§34.3 'nondelegable leases rejecting descendant requests before acceptance'; §4.22.2 ('A
	nondelegable lease authorizes no descendant lease ... an explicit descendant request through it
	fails before acceptance with OwnershipError'), §4.22.4; ADR-018 A9.3. A child holding a
	nondelegable lease forks a plain child first; then a fork and a collection each asking for a
	descendant lease through it are refused with OwnershipError — no block runs and no lease is
	established —, the earlier fork is unaffected, and the holder's lease still lives and still
	allocates."
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest refuseRedelegationFrom: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth) nondelegable.
		scope join ].
	self
		assert: #(false #OwnershipError #OwnershipError true #earlier false #allocated) asArray
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testChildrenForkedUnderALeaseReceiveDefaultLeasesBeneathIt [
	<conforms: 'F-34.3-209'>
	| region log nodes |
	"§34.3 'children accepted while a lease is selected receiving default allocation leases beneath
	it'; §4.3 (a selected allocation lease, beneath which the child's lease is then a descendant),
	§4.22.1, §4.22.3; ADR-018 A9.1. A child holding a lease into the owner's region forks one child
	while the lease is selected and one outside it. Both allocate under default leases — the first
	beneath the lease, in the region, the second beneath the holder's own default lease, in the
	owner's own region, which the owner had selected when it forked the holder. Both nodes reach
	the holder as results and the owner after the holder settled; only the first is a member of
	the region (a range of its children Array registers there)."
	region := OwnedRegion create.
	log := self newLog.
	nodes := TaskScope run: [ :scope |
		| holder |
		holder := scope
			fork: [ :authority | ConformanceRedelegationTest forkWhileSelecting: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		holder value ].
	self assert: #(#ok) asArray equals: (self entriesOf: log).
	self assert: #(#inside #outside) asArray equals: (nodes collect: [ :each | each payload ]) asArray.
	self shouldnt: [ region registerRangeOf: nodes first children from: 1 length: 1 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: nodes last children from: 1 length: 1 ] raise: InvalidFootprint
]

{ #category : #tests }
ConformanceRedelegationTest >> testAReturnWaitsForTheDefaultLeasesBeneathIt [
	<conforms: 'F-34.3-209'>
	| region log |
	"§4.22.6 ('A descendant lease cannot return until all leases issued beneath it have returned'),
	§4.16.1; ADR-018 A9.1, B.6. The holder forks a child while its lease is selected and returns
	the lease explicitly before joining: the return waits until the child, which holds a default
	lease beneath it, has settled."
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceRedelegationTest returnWhileDescendantsLive: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self assert: #(#childDone #returned true) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRedelegationTest >> testChildrenForkedUnderANondelegableLeaseAllocatePrivately [
	<conforms: 'F-34.3-206'>
	| region log answer |
	"§34.3 'children accepted while a nondelegable lease is selected receiving private allocation';
	§4.21.2 ('When the invoking execution's selected allocation domain is a nondelegable allocation
	lease, its children receive private allocation'), §4.22.2; ADR-018 A9.1, A9.3. The holder of
	F-34.3-209 under a nondelegable lease: the child it forks while the lease is selected has no
	default lease (AllocationDomain defaultLease is OwnershipError there, F-34.3-550), so the node it answers is child-private, and handing it over fails the child
	with BoundaryViolation, which the holder's join reports."
	region := OwnedRegion create.
	log := self newLog.
	answer := TaskScope run: [ :scope |
		| holder |
		holder := scope
			fork: [ :authority | ConformanceRedelegationTest forkWhileSelecting: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth) nondelegable.
		scope join.
		holder value ].
	self assert: #(#OwnershipError) asArray equals: (self entriesOf: log).
	self assert: #BoundaryViolation equals: answer
]
