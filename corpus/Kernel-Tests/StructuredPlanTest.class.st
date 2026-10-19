"The kernel's tests of the plans of structured operations (spec §4.15–4.16, §4.21–4.22, §11.4,
§11.9; ADR-018 B.3, B.5, B.7, C.1, E.1, F.4, F.5, J; WS-F3.6): a fork's ChildAuthority with its
lease handles by name, a read-only footprint lent to every invocation of a collection as one grant
the operation holds, the fresh result check of a result Array allocated under a selected lease,
the transfer collection's handoff made in the home region under one, a sealed destination refused
at a collection's acceptance, an empty operation checking what its plan declares and nothing it
would lend or issue (§11.2, round 3), a shared storage lent sequentially, reductions under their plans, and row 2 of §27.6.10 for a
plan (D.4: a fork or an invocation that cannot start, its plan's leases returned; skipped without
the cargo feature fault-injection). The conformance rows these shapes serve live in
Conformance-Borrowing, Conformance-Allocation and Conformance-Structured; the turn's side is
StructuredTurnTest."
Class {
	#name : #StructuredPlanTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
StructuredPlanTest >> liveLeases [
	"The live lease records (RuntimeDiagnostics ledgerCounts, ADR-018 J element 11)."
	^ RuntimeDiagnostics ledgerCounts at: 11
]

{ #category : #support }
StructuredPlanTest >> cellsOf: aLog [
	"The first six cells of aLog, as an Array."
	^ ((1 to: 6) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #support }
StructuredPlanTest >> requireFaultInjection [
	"Skip the test, before any scope opens, in an image without the fault hook (a skip inside a
	scope's body would reach its exit as a ScopeFailure, §10.8)."
	(RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission operation: #scopeRun nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #tests }
StructuredPlanTest >> testAForkHoldsItsLeasesByName [
	"ADR-018 E.1, B.2, C.1: a fork under a plan with a borrow and an allocation request receives a
	ChildAuthority holding a BorrowLease and an AllocationLease — leases in plan order, borrows
	first —, the AllocationLease by the name the plan gave it; another name is KeyNotFound. The
	child writes the lent range and allocates under the lease, and every lease returns when it
	settles."
	| region data range destination log before |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: data from: 1 length: 2.
	destination := OwnedRegion create.
	log := SharedStorage size: 8 initial: 0.
	before := self liveLeases.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| leases growth |
				leases := authority leases.
				log at: 1 put: leases size.
				log at: 2 put: ((leases at: 1) isKindOf: BorrowLease).
				log at: 3 put: ((leases at: 2) isKindOf: AllocationLease).
				growth := authority allocationNamed: #growth.
				log at: 4 put: growth == (authority allocations at: 1).
				log at: 5 put: ([ authority allocationNamed: #other. #found ] on: KeyNotFound do: [ :e | e return: #KeyNotFound ]).
				data at: 1 put: #lent.
				log at: 6 put: (growth allocateDuring: [ Array new: 3 ]) size ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: range }
				allocating: { AllocationRequest into: destination named: #growth }).
		scope join ].
	self assert: #(2 true true true #KeyNotFound 3) equals: (self cellsOf: log).
	self assert: #lent equals: (data at: 1).
	self assert: before equals: self liveLeases
]

{ #category : #tests }
StructuredPlanTest >> testAReadOnlyFootprintIsOneGrantForAWholeCollection [
	"ADR-018 B.7 (the integrator's decision on WS-A6's first question): a read-only footprint lent
	to every invocation of a collection is one grant the operation holds — its pid block —, not one
	lease record per position, so a collection wider than the ledger's lease capacity can borrow:
	while 300 invocations read the range, one lease more is live; afterwards none."
	| region data cells log before results |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: 7 ].
	cells := region registerRangeOf: data from: 1 length: 1.
	log := SharedStorage size: 1 initial: 0.
	before := self liveLeases.
	results := (1 to: 300)
		parallelCollect: [ :i |
			i = 1 ifTrue: [ log at: 1 put: (RuntimeDiagnostics ledgerCounts at: 11) ].
			(data at: 1) + i ]
		under: (BorrowRequest readOnly: cells).
	self assert: before + 1 equals: (log at: 1).
	self assert: 300 equals: results size.
	self assert: 8 equals: results first.
	self assert: 307 equals: results last.
	self assert: before equals: self liveLeases
]

{ #category : #tests }
StructuredPlanTest >> testAResultCollectionInFreshStorageHoldsOnlyWhatTheDestinationMay [
	"ADR-018 F.4 (§11.4): under a selected allocation lease a collection's result Array is fresh
	storage of the lease, so each result is also validated for the lease's destination. A child
	holding a lease into another region lends one of its own objects read-only to the callbacks,
	which hand it back: outside the selection the results reach the child, under it each
	invocation fails with BoundaryViolation — the destination's graph may not hold the child's
	object."
	| destination log |
	destination := OwnedRegion create.
	log := SharedStorage size: 8 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| own mine footprint growth |
				own := OwnedRegion create.
				mine := own allocateDuring: [ Array with: #mine ].
				footprint := own registerSubregionContaining: { mine }.
				growth := authority allocationNamed: #growth.
				log at: 1 put: ((#(1 2) parallelCollect: [ :i | mine ] under: (BorrowRequest readOnly: footprint)) first == mine).
				log at: 2 put: ([ growth allocateDuring: [ #(1 2) parallelCollect: [ :i | mine ] under: (BorrowRequest readOnly: footprint) ]. #collected ]
					on: CollectionFailure
					do: [ :failure | failure return: failure failures first className ]).
				#done ]
			under: (AllocationRequest into: destination named: #growth).
		scope join ].
	self assert: true equals: (log at: 1).
	self assert: #BoundaryViolation equals: (log at: 2)
]

{ #category : #tests }
StructuredPlanTest >> testAHandoffUnderASelectedLeaseIsMadeInTheHomeRegion [
	"ADR-018 F.5 (§11.9.1, §11.9.3): a transfer collection's result collection holds the roots of
	units claimed into the invoking domain, so the invoker allocates it in its home region even
	under a selected allocation lease — never in fresh storage of the lease's destination. A child
	holding a lease runs one under the selection: the roots are its own to write, and the
	collection is its own, which the destination's fresh storage refuses to hold (B.4 step 5)."
	| destination log |
	destination := OwnedRegion create.
	log := SharedStorage size: 8 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| growth roots fresh |
				growth := authority allocationNamed: #growth.
				roots := growth allocateDuring: [
					(1 to: 2) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ] ].
				(roots at: 2) at: 1 put: 20.
				log at: 1 put: (roots inject: 0 into: [ :sum :root | sum + root first ]).
				fresh := growth allocateDuring: [ Array new: 1 ].
				log at: 2 put: ([ fresh at: 1 put: roots. #stored ] on: BoundaryViolation do: [ :e | e return: #BoundaryViolation ]).
				#done ]
			under: (AllocationRequest into: destination named: #growth).
		scope join ].
	self assert: 21 equals: (log at: 1).
	self assert: #BoundaryViolation equals: (log at: 2)
]

{ #category : #tests }
StructuredPlanTest >> testASealedDestinationRefusesTheCollection [
	"ADR-018 J (the integrator's decision 4 of F3.6; §4.21.2, §4.17.1): an allocation request into
	a region that a transfer unit seals is refused at the collection's acceptance with
	RegionSealed, WS-A8's category, before any callback runs; unsealed, the same plan is accepted
	and each invocation finds its lease by name."
	| region unit log |
	region := OwnedRegion create.
	unit := TransferUnit define: region.
	log := SharedStorage size: 2 initial: 0.
	self
		assert: #RegionSealed
		equals: ([ #(1 2) parallelDo: [ :i | log at: i put: #ran ] under: (AllocationRequest into: region named: #growth). #accepted ]
			on: RegionSealed
			do: [ :e | e return: #RegionSealed ]).
	self assert: #(0 0) equals: { log at: 1. log at: 2 }.
	unit unseal.
	#(1 2)
		parallelDo: [ :i :authority | log at: i put: ((authority allocationNamed: #growth) isKindOf: AllocationLease) ]
		under: (AllocationRequest into: region named: #growth).
	self assert: #(true true) equals: { log at: 1. log at: 2 }
]

{ #category : #tests }
StructuredPlanTest >> testAnEmptyOperationChecksWhatItsPlanDeclares [
	"§11.2 (WS-C5's question 1, round 3): an operation over empty input establishes its plan and
	its captures before it answers, so what they declare fails alike over #() and #(1) —
	exclusiveEach: with more footprints than positions InvalidArgument, a mutable capture
	without a snapshot InvalidCapture. What the plan would lend or issue is judged for a holder
	only, and an empty operation has none (§4.15.3 step 1): over #() an unregistered footprint, a
	sealed destination and a descendant request through a nondelegable lease (§4.22.2) answer the
	empty result, the receiver or the initial value, over #(1) they are refused before any
	callback runs."
	<expectsBoundaryRejection>
	| region data range gone sealed log before var counter |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: data from: 1 length: 2.
	gone := region registerRangeOf: (region allocateDuring: [ Array new: 1 ]) from: 1 length: 1.
	region unregister: gone.
	sealed := OwnedRegion create.
	TransferUnit define: sealed.
	counter := 0.
	before := self liveLeases.
	#(#() #(1)) do: [ :input |
		self should: [ input parallelCollect: [ :i | i ] under: (BorrowRequest exclusiveEach: ((0 to: input size) collect: [ :k | range ]) asArray) ] raise: InvalidArgument.
		self should: [ input parallelCollect: [ :i | counter ] ] raise: InvalidCapture ].
	self assert: #() equals: (#() parallelCollect: [ :i | i ] under: (BorrowRequest exclusive: gone)).
	self assert: #() equals: (#() parallelDo: [ :i | i ] under: (BorrowRequest readOnly: gone)).
	self assert: 7 equals: (#() parallelReduceFixed: [ :a :b | a + b ] initial: 7 under: (BorrowRequest readOnly: gone)).
	self assert: #() equals: (#() parallelDo: [ :i | i ] under: (AllocationRequest into: sealed named: #growth)).
	self assert: #() equals: (#() parallelCollect: [ :i | i ] under: (BorrowRequest exclusiveEach: #())).
	self assert: #() equals: (#() parallelCollect: [ :i | counter ] under: #(counter) asCapturePlan).
	self should: [ #(1) parallelCollect: [ :i | i ] under: (BorrowRequest exclusive: gone) ] raise: InvalidFootprint.
	self should: [ #(1) parallelDo: [ :i | i ] under: (BorrowRequest readOnly: gone) ] raise: InvalidFootprint.
	self should: [ #(1) parallelDo: [ :i | i ] under: (AllocationRequest into: sealed named: #growth) ] raise: RegionSealed.
	log := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | | growth |
				growth := authority allocationNamed: #growth.
				log at: 1 put: growth isDelegable.
				log at: 2 put: (#() parallelCollect: [ :i :a | i ] under: (AllocationRequest fromLease: growth named: #growth)) size.
				log at: 3 put: ([ #(1) parallelCollect: [ :i :a | i ] under: (AllocationRequest fromLease: growth named: #growth). #accepted ]
					on: OwnershipError
					do: [ :e | e return: #refused ]) ]
			under: (AllocationRequest into: region named: #growth) nondelegable.
		scope join ].
	self assert: { false. 0. #refused } equals: { log at: 1. log at: 2. log at: 3 }.
	self assert: before equals: self liveLeases
]

{ #category : #tests }
StructuredPlanTest >> testASharedStorageLentSequentiallyGrantsEachInvocationInTurn [
	"ADR-018 B.5, B.7 (§4.16.4): a shared storage lent sequentially is exclusive to one invocation
	at a time, in input order, each grant made — its storage marked — once the previous holder has
	returned, as the acceptance marks the storage of its grants; the holder reads and writes
	through a SharedReference, and each invocation arrives at #leaseGranted (I). The writes land in
	input order, and the owner writes again afterwards."
	| control shared trace |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	#(1 2 3 4)
		parallelDo: [ :i | shared at: 1 put: (shared at: 1) * 10 + i ]
		under: (BorrowRequest sequential: control footprint).
	self assert: 1234 equals: (shared at: 1).
	trace := RuntimeDiagnostics checkpointTrace.
	self assert: 4 equals: (trace select: [ :each | each == #leaseGranted ]) size.
	shared at: 1 put: #owner.
	self assert: #owner equals: (shared at: 1)
]

{ #category : #tests }
StructuredPlanTest >> testAForkThatCannotStartReturnsItsPlansLeases [
	"Row 2 of §27.6.10 for a plan (ADR-018 D.4, C-6-012's neighbour): an accepted fork that cannot
	begin settles with a minimal failure, and the leases its plan accepted with it — a borrow and an
	allocation lease — return at that settlement; the owner writes the lent range again."
	| region data range destination before failure |
	self requireFaultInjection.
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 1 ].
	range := region registerRangeOf: data from: 1 length: 1.
	destination := OwnedRegion create.
	before := self liveLeases.
	failure := TaskScope run: [ :scope |
		self
			assert: (RuntimeFaultInjection failAt: #afterChildAcceptance class: #application operation: #scopeFork nth: 1 during: [
				scope
					fork: [ data at: 1 put: #child ]
					under: (CapturePlan
						snapshotting: nil
						borrowing: { BorrowRequest exclusive: range }
						allocating: { AllocationRequest into: destination named: #growth }) ]).
		[ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ] ].
	self assert: #applicationExhaustion equals: failure failures first reason.
	self assert: before equals: self liveLeases.
	data at: 1 put: #owner.
	self assert: #owner equals: (data at: 1)
]

{ #category : #tests }
StructuredPlanTest >> testAnInvocationThatCannotStartReturnsThePlansLeases [
	"Row 2 of §27.6.10 for a plan (ADR-018 D.4, F.3; Companion §4.5): the second invocation of a
	disjoint plan cannot materialise — an operation-level failure that cancels the unstarted
	positions —, and every position's borrow returns, started or not, before the
	CollectionFailure is delivered; the owner writes every range again."
	| region data ranges before var failure |
	self requireFaultInjection.
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 3 ].
	ranges := region registerDisjointRanges: { { data. 1. 1 }. { data. 2. 1 }. { data. 3. 1 } }.
	before := self liveLeases.
	self
		assert: (RuntimeFaultInjection failAt: #afterChildAcceptance class: #application operation: #collectionInvoke nth: 2 during: [
			failure := [ #(1 2 3) parallelDo: [ :i | data at: i put: i ] under: (BorrowRequest exclusiveEach: ranges). nil ]
				on: CollectionFailure
				do: [ :f | f return: f ] ]).
	self assert: 1 equals: failure operationFailures size.
	self assert: #applicationExhaustion equals: failure operationFailures first reason.
	self assert: before equals: self liveLeases.
	1 to: 3 do: [ :i | data at: i put: #owner ].
	self assert: #(#owner #owner #owner) equals: data
]

{ #category : #tests }
StructuredPlanTest >> testAReductionTakesItsPlan [
	"ADR-018 F.6, B.7: a reduction's invocations read a footprint lent read-only to the whole
	operation, and a fixed tree lends a shared storage sequentially — each node in left-to-right
	postorder holding it alone: over the leaves 0, 1, 2, 3, 4 the nodes' right operands are 1, 3,
	5 (the node (2 3)'s result) and 4; every lease returns when the reduction answers."
	| region data cells control shared before |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: 10 ].
	cells := region registerRangeOf: data from: 1 length: 1.
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	before := self liveLeases.
	self assert: 65 equals: ((1 to: 5) parallelReduceFixed: [ :a :b | a + b + (data at: 1) ] initial: 0 under: (BorrowRequest readOnly: cells)).
	self assert: 21 equals: ((1 to: 6) parallelReduce: [ :a :b | a + b ] initial: 0 under: (BorrowRequest readOnly: cells)).
	self
		assert: 10
		equals: ((1 to: 4)
			parallelReduceFixed: [ :a :b | shared at: 1 put: (shared at: 1) * 10 + b. a + b ]
			initial: 0
			under: (BorrowRequest sequential: control footprint)).
	self assert: 1354 equals: (shared at: 1).
	self assert: before equals: self liveLeases
]
