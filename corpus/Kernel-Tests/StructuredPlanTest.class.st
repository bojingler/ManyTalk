"The kernel's tests of the plans of structured operations (spec §4.15–4.16, §4.21–4.22, §11.4,
§11.9; ADR-018 B.3, B.5, B.7, C.1, E.1, F.4, F.5, J; WS-F3.6): a fork's ChildAuthority with its
lease handles by name, a read-only footprint lent to every invocation of a collection as one grant
the operation holds, the fresh result check of a result Array allocated under a selected lease,
a sealed destination refused at a collection's acceptance, an operation over empty input judged as
one over any other (§11.2) — what its plan would cover, where its children would allocate —, a
shared storage lent sequentially, reductions under their plans, row 2 of §27.6.10 for a
plan (D.4: a fork or an invocation that cannot start, its plan's leases returned; skipped without
the cargo feature fault-injection), and a plan that others may change while its operation runs, which
reads it once (the amendment to B.3). The conformance rows these shapes serve live in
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
	self assert: #(2 true true true #KeyNotFound 3) asArray equals: (self cellsOf: log).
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
	self assert: #(0 0) asArray equals: { log at: 1. log at: 2 }.
	unit unseal.
	#(1 2)
		parallelDo: [ :i :authority | log at: i put: ((authority allocationNamed: #growth) isKindOf: AllocationLease) ]
		under: (AllocationRequest into: region named: #growth).
	self assert: #(true true) asArray equals: { log at: 1. log at: 2 }
]

{ #category : #tests }
StructuredPlanTest >> testAnEmptyOperationTakesWhatItsPlanWouldCover [
	"§11.2 'Empty input', §6.8.7: what a plan's footprint admits as a capture or an initial value it
	admits over empty input too, though nothing is lent. A plan that lends one footprint to each
	position names none over #(), so it cannot show that it covers a capture of the invoker's own
	storage: that is accepted, and only that — a block fails under the same plan. Without a plan the
	capture is refused. The initial value is answered itself, and the invoker still writes it."
	<expectsBoundaryRejection>
	| region data range block |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: data from: 1 length: 2.
	block := [ data ].
	{ BorrowRequest exclusive: range. BorrowRequest readOnly: range. BorrowRequest sequential: range. BorrowRequest exclusiveEach: #() } do: [ :plan |
		self assert: #() equals: (#() parallelDo: [ :i | data at: i put: i ] under: plan).
		self assert: #() asArray equals: (#() parallelCollect: [ :i | data at: i ] under: plan).
		self assert: data == (#() parallelReduceFixed: [ :a :b | a ] initial: data under: plan).
		self should: [ #() parallelDo: [ :i | block value ] under: plan ] raise: BoundaryViolation ].
	self should: [ #() parallelDo: [ :i | data at: i put: i ] ] raise: BoundaryViolation.
	self should: [ #() parallelReduceFixed: [ :a :b | a ] initial: data ] raise: BoundaryViolation.
	data at: 1 put: #owner.
	self assert: #owner equals: (data at: 1)
]

{ #category : #tests }
StructuredPlanTest >> testAPlanLendsOneFootprintToAllAndOneToEach [
	"§6.8.7, §7.1; ADR-018 B.4, B.7: every invocation captures the table that the plan lends to all of
	them, and takes the cell that it lends to this one. A cell that the plan lends to another
	invocation is refused."
	<expectsBoundaryRejection>
	| region table cells shared own plan |
	region := OwnedRegion create.
	table := region allocateDuring: [ Array with: 10 ].
	cells := region allocateDuring: [ (1 to: 3) asArray collect: [ :i | Array with: i ] ].
	shared := region registerRangeOf: table from: 1 length: 1.
	own := cells collect: [ :cell | region registerRangeOf: cell from: 1 length: 1 ].
	plan := [ :each | CapturePlan build: [ :builder | builder readOnly: shared; exclusiveEach: each ] ].
	cells parallelDo: [ :cell | cell at: 1 put: (cell at: 1) + (table at: 1) ] under: (plan value: own).
	self assert: #(11 12 13) asArray equals: (cells collect: [ :cell | cell at: 1 ]).
	self
		should: [
			cells
				parallelDo: [ :cell | cell at: 1 put: 0 ]
				under: (plan value: { own at: 2. own at: 1. own at: 3 }) ]
		raise: BoundaryViolation.
	self assert: 11 equals: ((cells at: 1) at: 1)
]

{ #category : #tests }
StructuredPlanTest >> testAnEmptyOperationIsRefusedWhereNoChildWouldBeAccepted [
	"§11.2 'Empty input' ('The place of the operation'), §4.21.2: children allocate by default in
	the domain their invoker selected, so where that domain takes no lease every operation is
	refused over #() as over #(1): in a sealed region, and in one the operation's own plan lends
	read-only as a whole. With private allocation the operations that answer no new collection
	succeed."
	| region whole outcomes private inputs var unit |
	region := OwnedRegion create.
	whole := BorrowRequest readOnly: region control wholeRegionFootprint.
	private := AllocationRequest private.
	inputs := { #(). #(1) }.
	outcomes := SharedStorage size: 8 initial: nil.
	region allocateDuring: [
		1 to: 2 do: [ :i |
			outcomes at: i put: ([ (inputs at: i) parallelDo: [ :each | each ] under: whole. #ok ] on: InvalidFootprint do: [ :e | e return: #InvalidFootprint ]) ].
		unit := TransferUnit define: region.
		1 to: 2 do: [ :i |
			outcomes at: i + 2 put: ([ (inputs at: i) parallelDo: [ :each | each ]. #ok ] on: RegionSealed do: [ :e | e return: #RegionSealed ]).
			outcomes at: i + 4 put: ([ (inputs at: i) parallelReduceFixed: [ :a :b | a ] initial: 7. #ok ] on: RegionSealed do: [ :e | e return: #RegionSealed ]).
			outcomes at: i + 6 put: ((inputs at: i) parallelReduceFixed: [ :a :b | a ] initial: 7 under: private) ].
		unit unseal ].
	self
		assert: #(#InvalidFootprint #InvalidFootprint #RegionSealed #RegionSealed #RegionSealed #RegionSealed 7 7) asArray
		equals: ((1 to: 8) collect: [ :i | outcomes at: i ]) asArray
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
	self assert: #(#owner #owner #owner) asArray equals: data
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

{ #category : #fixtures }
StructuredPlanTest class >> planBorrowing: requests [
	"A plan that is not completed: ordinary storage, which its owner may lend."
	^ self fill: CapturePlan basicNew borrowing: requests
]

{ #category : #fixtures }
StructuredPlanTest class >> fill: aPlan borrowing: requests [
	^ aPlan
		setSnapshotting: #() borrowing: requests allocating: #() answering: nil supervised: false key: '' requestKey: nil;
		yourself
]

{ #category : #fixtures }
StructuredPlanTest class >> outcomesOfAPlanLentAt: anIndex [
	"In a structured child: lend the slot anIndex of a plan to a child of its own, and hand the plan to
	every operation that takes one. Answers what came of each."
	| plan lent flag |
	plan := self planBorrowing: #().
	lent := (AllocationDomain defaultLease temporarySlotsOf: plan indices: { anIndex }) first.
	flag := SharedStorage size: 2 initial: 0.
	^ TaskScope run: [ :scope | | outcomes outcomeOf |
		scope
			fork: [
				flag at: 1 put: 1.
				[ (flag at: 2) = 0 ] whileTrue: [ Processor yield ] ]
			under: (BorrowRequest exclusive: lent).
		[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ].
		outcomeOf := [ :operation | [ operation value. #accepted ] on: Error do: [ :e | e return: e class name asSymbol ] ].
		outcomes := {
			outcomeOf value: [ scope fork: [ 1 ] under: plan ].
			outcomeOf value: [ scope forkAll: { [ 1 ]. [ 2 ] } under: plan ].
			outcomeOf value: [ #(1 2) parallelDo: [ :i | i ] under: plan ].
			outcomeOf value: [ #() parallelDo: [ :i | i ] under: plan ].
			outcomeOf value: [ #(1 2) parallelReduceFixed: [ :a :b | a + b ] initial: 0 under: plan ].
			outcomeOf value: [ [ 1 ] futureUnder: plan ].
			outcomeOf value: [ Task execute: [ 1 ] under: plan ].
			outcomeOf value: [ [ 1 ] asSafeCallableUnder: plan ] }.
		flag at: 2 put: 1.
		scope join.
		outcomes asReadOnlyCopy ]
]

{ #category : #tests }
StructuredPlanTest >> testAPlanWithALentPartIsNotRead [
	"§4.15.6: whoever has lent a part exclusively may not read it, and neither does the runtime on its
	behalf. Nothing is accepted. First the names of the plan, then its answers: a façade in the corpus reads
	the one or the other itself, but never both."
	#(1 6) do: [ :index | | outcomes |
		outcomes := TaskScope run: [ :scope | | child |
			child := scope fork: [ StructuredPlanTest outcomesOfAPlanLentAt: index ].
			scope join.
			child value ].
		self assert: 8 equals: outcomes size.
		outcomes do: [ :each | self assert: #AccessSuspended equals: each ] ]
]

{ #category : #tests }
StructuredPlanTest >> testAnInvocationThatChangesThePlanChangesNothing [
	"The plan itself is lent to one invocation after the other, and each puts into it what no plan holds. The
	next one starts under the plan as it was accepted."
	| region plan log |
	region := OwnedRegion create.
	plan := region allocateDuring: [ CapturePlan basicNew ].
	self class
		fill: plan
		borrowing: { BorrowRequest sequential: (region registerSubregionContaining: { plan }) }.
	log := SharedStorage size: 1 initial: 0.
	#(1 2 3) parallelDo: [ :i |
		plan instVarNamed: 'answering' put: 7.
		plan instVarNamed: 'borrowing' put: 7.
		log at: 1 put: (log at: 1) * 10 + i ] under: plan.
	self assert: 123 equals: (log at: 1)
]

{ #category : #tests }
StructuredPlanTest >> testAnInvocationThatChangesTheRequestsChangesNothing [
	"The same with the Array of the requests, which each invocation's ChildAuthority is made from."
	| region requests footprint seen |
	region := OwnedRegion create.
	requests := region allocateDuring: [ Array new: 1 ].
	footprint := region registerRangeOf: requests from: 1 length: 1.
	requests at: 1 put: (BorrowRequest sequential: footprint).
	seen := #(1 2 3)
		parallelCollect: [ :i :mine |
			requests at: 1 put: 7.
			{ mine leases size. mine leases first footprint == footprint } asReadOnlyCopy ]
		under: (self class planBorrowing: requests).
	seen do: [ :each |
		self assert: 1 equals: (each at: 1).
		self assert: (each at: 2) ]
]
