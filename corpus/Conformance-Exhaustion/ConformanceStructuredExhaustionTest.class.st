"Conformance tests of the stage-4 exhaustion rows (spec §27.6.10 rows 1, 2, 4, 5 and 7 for
structured execution; Companion §4, §6; ADR-018 D.4 with the fault operations of A.3): a caught
fork admission failure leaves earlier children active and the scope open (C-6-011), a failed
atomic plan accepts nothing of the plan (C-6-012), a materialisation failure after a
collection's admission is an operation-level failure whose unstarted invocations settle
cancelled without running (C-6-013) and whose transfer results are all disposed of (C-6-014),
a reduction whose node cannot be given its operands fails at the operation's level and keeps what
the operands' producers did, every grant returned (F-34.3-407, X-27.6.10-10, §12.6),
a failure while a transfer collection assembles its result claims nothing and discards every
escrowed unit (X-27.6.10-04), a nested lease return completes descendant-first under an injected
probe (X-27.6.10-05), and a failure while the aggregate is built delivers the operation's
preallocated, explicitly truncated minimal failure, failure still over cancellation
(X-27.6.10-07). A child that memory refuses an ordinary allocation ends with the safe resource failure, and
gives back what it held (F-34.3-908, X-27.6.10-11, §27.6.8).

As in ConformanceExhaustionTest, every other test runs its scenario under
RuntimeFaultInjection failAt:class:operation:nth:during: with the operation discriminators of
ADR-018 A.3 (#scopeFork, #collectionAdmit, #collectionInvoke, #collectionHandoff, #leaseReturn,
#aggregateBuild) and asserts that the governor fired, so that no injection passes vacuously; an
image without the cargo feature fault-injection skips them ('needs feature fault-injection').
Written by WS-D4 (round 1) as skeletons; every test runs since WS-F3.6 (ADR-018 N), in the
fault-injection build. X-27.6.10-05's proof that the return
allocates nothing is the Rust companion WS-A8 writes (mt-conformance::lease_rows)."
Class {
	#name : #ConformanceStructuredExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #running }
ConformanceStructuredExhaustionTest >> setUp [
	"The tests compare the counts of the whole image (SystemAtRest)."
	super setUp.
	SystemAtRest awaitFor: self
]

{ #category : #injecting }
ConformanceStructuredExhaustionTest >> failAt: pointSymbol class: classSymbol operation: operationSymbol nth: anInteger during: aBlock [
	"Run aBlock with the governor of RuntimeFaultInjection installed; answer true when it fired,
	skip the test when the image has no fault hook (the primitive answers #notAvailable), and
	fail the test when the injection point was never reached."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: classSymbol operation: operationSymbol nth: anInteger during: aBlock.
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self
		assert: fired == true
		description: 'the injection point ', pointSymbol printString, ' of ', operationSymbol printString, ' was never reached'.
	^ true
]

{ #category : #injecting }
ConformanceStructuredExhaustionTest >> failAt: pointSymbol class: classSymbol operation: operationSymbol during: aBlock [
	"failAt:class:operation:nth:during: with nth: 1."
	^ self failAt: pointSymbol class: classSymbol operation: operationSymbol nth: 1 during: aBlock
]

{ #category : #injecting }
ConformanceStructuredExhaustionTest >> requireFaultInjection [
	"Skip the test before any scope opens in an image without the fault hook: a skip inside a
	scope's body ends the body with an unhandled exception, which the scope's exit delivers as a
	ScopeFailure (§10.8; ADR-018 E.6), not as a skip."
	(RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission operation: #scopeRun nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #fixture }
ConformanceStructuredExhaustionTest >> footprint [
	"RuntimeDiagnostics ledgerCounts: { children. childrenCapacity. endpoints.
	endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits.
	regions. sharedStorages. leases. leasesCapacity. scopes. aggregatesCapacity.
	temporaryFootprints } (ADR-011 C.4, ADR-018 J)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #fixture }
ConformanceStructuredExhaustionTest >> operationRecordsOf: aFootprint [
	"The records a structured operation holds while it lives: { children. leases. scopes }."
	^ Array with: (aFootprint at: 1) with: (aFootprint at: 11) with: (aFootprint at: 13)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testCaughtForkAdmissionFailureLeavesEarlierChildrenActive [
	<conforms: 'C-6-011'>
	| log flag |
	"Companion §4.2, §6 'a caught fork resource failure leaving earlier children active'
	(§27.6.10 row 1; ADR-018 E.3, D.4 row 1 with the discriminator #scopeFork): with the
	admission step of the second fork failing, that fork signals ResourceExhausted
	synchronously to the owner and creates no child — its block never runs, the ledger counts
	are unchanged — and is no failed child; the first child keeps running, the scope stays
	open, a third fork is accepted, and the join succeeds with the two accepted children."
	self requireFaultInjection.
	log := SharedStorage size: 3 initial: nil.
	flag := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		| first before var second third |
		first := scope fork: [
			log at: 1 put: #firstRan.
			[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
			#first ].
		before := self footprint.
		self failAt: #beforeCompoundAcceptance class: #admission operation: #scopeFork during: [
			second := [ scope fork: [ log at: 2 put: #secondRan. #second ] ]
				on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
		self assert: #exhausted equals: second.
		self assert: before equals: self footprint.
		self assert: #open equals: scope state.
		third := scope fork: [ log at: 3 put: #thirdRan. #third ].
		flag at: 1 put: 1.
		self assert: scope == scope join.
		self assert: #first equals: first value.
		self assert: #third equals: third value ].
	self assert: #firstRan equals: (log at: 1).
	self assert: (log at: 2) isNil.
	self assert: #thirdRan equals: (log at: 3)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testCaughtForkHandleFailureLeavesEarlierChildrenActive [
	<conforms: 'C-6-011'>
	| log flag |
	"Companion §4.2 with the application allocation of the fork's handle failing (§27.6.10 row
	1, the #application class; ADR-018 B.3 step 2: the reservation made before it is released):
	the fork signals ResourceExhausted, no child exists, the ledger counts are unchanged, the
	earlier child runs on and the scope accepts the next fork."
	self requireFaultInjection.
	log := SharedStorage size: 3 initial: nil.
	flag := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		| first before var second third |
		first := scope fork: [
			log at: 1 put: #firstRan.
			[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
			#first ].
		before := self footprint.
		self failAt: #beforeCompoundAcceptance class: #application operation: #scopeFork during: [
			second := [ scope fork: [ log at: 2 put: #secondRan. #second ] ]
				on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
		self assert: #exhausted equals: second.
		self assert: before equals: self footprint.
		third := scope fork: [ log at: 3 put: #thirdRan. #third ].
		flag at: 1 put: 1.
		scope join.
		self assert: #first equals: first value.
		self assert: #third equals: third value ].
	self assert: (log at: 2) isNil
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testAtomicForkPlanFailureAcceptsNothingOfThePlan [
	<conforms: 'C-6-012'>
	| region data ranges log flag blocks |
	"Companion §4.3, §6 'atomic-plan resource failure accepting no partial plan' (§4.16.3;
	ADR-018 B.3, B.7, D.4 row 1): forkAll:under: with a disjoint plan — footprint i to block i —
	whose admission step fails signals ResourceExhausted and establishes no child, no lease and
	no grant of the plan: neither block runs, the ledger counts are unchanged and the owner still
	writes both ranges; a child the scope accepted earlier is unaffected and runs to its end; the
	same plan is accepted afterwards."
	self requireFaultInjection.
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 4 ].
	ranges := region registerDisjointRanges: { { data. 1. 2 }. { data. 3. 2 } }.
	log := SharedStorage size: 3 initial: nil.
	flag := SharedStorage size: 1 initial: 0.
	blocks := {
		[ data at: 1 put: #a. log at: 2 put: #aRan. #a ].
		[ data at: 3 put: #b. log at: 3 put: #bRan. #b ] }.
	TaskScope run: [ :scope |
		| earlier before var refused accepted |
		earlier := scope fork: [
			log at: 1 put: #earlierRan.
			[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
			#earlier ].
		before := self footprint.
		self failAt: #beforeCompoundAcceptance class: #admission operation: #scopeFork during: [
			refused := [ scope forkAll: blocks under: (BorrowRequest exclusiveEach: ranges) ]
				on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
		self assert: #exhausted equals: refused.
		self assert: before equals: self footprint.
		self assert: (log at: 2) isNil.
		self assert: (log at: 3) isNil.
		data at: 1 put: #owner.
		data at: 3 put: #owner.
		flag at: 1 put: 1.
		accepted := scope forkAll: blocks under: (BorrowRequest exclusiveEach: ranges).
		scope join.
		self assert: #earlier equals: earlier value.
		self assert: #(#a #b) asArray equals: (accepted collect: [ :each | each value ]) asArray ].
	self assert: #earlierRan equals: (log at: 1).
	self assert: #a equals: (data at: 1).
	self assert: #b equals: (data at: 3)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testAtomicCollectionPlanFailureRunsNoCallback [
	<conforms: 'C-6-012'>
	| region data ranges log before var refused |
	"Companion §4.3–4.4 (§4.16.3; ADR-018 F.2, D.4 row 1 with #collectionAdmit): a collection
	whose disjoint plan's admission step fails signals ResourceExhausted before any callback: no
	callback runs, no lease, scope or child record is left, the owner still writes the ranges;
	afterwards the same operation is admitted and each callback writes its range."
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 4 ].
	ranges := region registerDisjointRanges: { { data. 1. 2 }. { data. 3. 2 } }.
	log := SharedStorage size: 4 initial: nil.
	before := self footprint.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #collectionAdmit during: [
		refused := [ #(1 3) parallelDo: [ :start | data at: start put: #written. log at: start put: #ran ] under: (BorrowRequest exclusiveEach: ranges). #admitted ]
			on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
	self assert: #exhausted equals: refused.
	self assert: before equals: self footprint.
	self assert: (log at: 1) isNil.
	self assert: (log at: 3) isNil.
	data at: 1 put: #owner.
	self assert: #owner equals: (data at: 1).
	#(1 3) parallelDo: [ :start | data at: start put: #written. log at: start put: #ran ] under: (BorrowRequest exclusiveEach: ranges).
	self assert: #ran equals: (log at: 1).
	self assert: #ran equals: (log at: 3).
	self assert: #written equals: (data at: 3)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testPostAdmissionFailureSettlesUnstartedInvocations [
	<conforms: 'C-6-013'>
	| started before var outcome after entries |
	"Companion §4.5, §6 'post-admission collection resource failure settling unstarted
	invocations' (§27.6.7, §11.6; ADR-018 F.3, D.4 row 2 with #collectionInvoke): the
	materialisation of the second invocation fails after the operation's admission. That is an
	operation-level failure, not a callback failure: parallelCollect: signals a CollectionFailure
	with one operation failure (applicationExhaustion), no child failure and the cancellation of
	the unfinished invocations incorporated; the invocation that could not materialise never ran,
	those started are cancelled, those not started settle cancelled without running, no partial
	result is answered, and the operation's records are gone."
	started := SharedStorage size: 8 initial: nil.
	before := self footprint.
	self failAt: #afterChildAcceptance class: #application operation: #collectionInvoke nth: 2 during: [
		outcome := [ (1 to: 8) parallelCollect: [ :i |
				started at: i put: #started.
				[ true ] whileTrue: [ Processor yield ].
				i ] ]
			on: CollectionFailure do: [ :e | e return: e ] ].
	after := self footprint.
	entries := (1 to: 8) collect: [ :i | started at: i ].
	self assert: (outcome isKindOf: CollectionFailure).
	self assert: #collect equals: outcome kind.
	self assert: outcome failures isEmpty.
	self assert: 1 equals: outcome operationFailures size.
	self assert: #applicationExhaustion equals: outcome operationFailures first reason.
	self assert: outcome cancellation notNil.
	self assert: (entries count: [ :each | each isNil ]) >= 1.
	self assert: (entries allSatisfy: [ :each | each isNil or: [ each == #started ] ]).
	self assert: (self operationRecordsOf: before) equals: (self operationRecordsOf: after)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testPostAdmissionFailureDisposesOfEveryTransferResult [
	<conforms: 'C-6-014'>
	| published before var outcome after |
	"Companion §4.5 step 6, §6 'transfer-result cleanup after post-admission failure' (§11.9.4,
	§11.9.5; ADR-018 F.5, D.4 row 2 with #collectionInvoke): the materialisation of the third
	invocation of parallelCollectTransfer: fails after admission. The operation signals a
	CollectionFailure with the operation-level failure and no child failure, claims no unit and
	leaves no endpoint behind: every private endpoint was abandoned and every unit an invocation
	had published was discarded — the ready, pending and live endpoint counts are those before
	the operation and at most one unit per published invocation was discarded —, and its records
	are gone."
	published := SharedStorage size: 4 initial: nil.
	before := self footprint.
	self failAt: #afterChildAcceptance class: #application operation: #collectionInvoke nth: 3 during: [
		outcome := [ (1 to: 4) parallelCollectTransfer: [ :i |
				published at: i put: #built.
				TransferResult build: [ Array with: i ] ] ]
			on: CollectionFailure do: [ :e | e return: e ] ].
	after := self footprint.
	self assert: (outcome isKindOf: CollectionFailure).
	self assert: #collectTransfer equals: outcome kind.
	self assert: outcome failures isEmpty.
	self assert: 1 equals: outcome operationFailures size.
	self assert: (before at: 3) equals: (after at: 3).
	self assert: (before at: 5) equals: (after at: 5).
	self assert: (before at: 6) equals: (after at: 6).
	self assert: (after at: 8) - (before at: 8) <= (((1 to: 4) collect: [ :i | published at: i ]) count: [ :each | each notNil ]).
	self assert: (self operationRecordsOf: before) equals: (self operationRecordsOf: after)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testAChildThatMemoryRefusesAnAllocationGivesBackWhatItHeld [
	<conforms: 'F-34.3-908'>
	<conforms: 'X-27.6.10-11'>
	<conforms: 'F-34.3-142'>
	| region control cells before var outcome |
	"§34.3 'a child that has borrowed storage, and whose allocation outside an allocation lease fails because
	memory is exhausted: its creator receiving the safe resource failure and going on, and the storage that was
	lent to the child accessible again', and §27.6.10 'its grants, leases, and escrow are returned or disposed of'
	(§27.6.8). The child holds a loan of cells, an allocation lease into region and a transfer that nobody has
	claimed, and asks for more words than any heap may have. That is refused as a full heap refuses less, so no
	fault hook is needed, and the test runs in every build. Whether a cleanup block of the child runs is left open;
	heap_limit.rs shows that none does."
	region := OwnedRegion create.
	control := SharedStorage managedSize: 3 initial: nil.
	cells := control readWrite.
	before := self footprint.
	outcome := [ TaskScope run: [ :scope |
		scope
			fork: [ :authority | | endpoint producer |
				endpoint := TransferReceiver new.
				producer := [ TransferResult build: [ Array new: 3 ] ] futureTransferTo: endpoint.
				[ endpoint state == #ready ] whileFalse: [ Processor yield ].
				(authority allocationNamed: #growth) allocateDuring: [ Array new: 3 ].
				cells at: 1 put: #inside.
				(Array new: (1 bitShift: 40)) size ]
			under: (BorrowRequest exclusive: control footprint) , (AllocationRequest into: region named: #growth).
		scope join.
		#noFailure ] ]
		on: ScopeFailure
		do: [ :e | e return: { e failures size. e failures first tag } ].
	self assert: { 1. #ResourceExhausted } equals: outcome.
	cells at: 2 put: #after.
	self assert: #(#inside #after) asArray equals: { cells at: 1. cells at: 2 }.
	self assert: 3 equals: (region allocateDuring: [ Array new: 3 ]) size.
	self assert: (self operationRecordsOf: before) equals: (self operationRecordsOf: self footprint).
	self assert: (before at: 6) equals: (self footprint at: 6).
	self assert: (before at: 8) + 1 equals: (self footprint at: 8)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testAFailedOperandDeliveryIsAnOperationLevelFailure [
	<conforms: 'F-34.3-407'>
	<conforms: 'X-27.6.10-10'>
	<conforms: 'F-34.3-142'>
	| cells inside data lent range before var failure var seen |
	"§34.3 'resource failure at operand delivery reported as an operation-level failure, with the
	producing invocations' outcomes and contributions retained and no combining failure reported'
	(§12.6 'Operand delivery', §12.7; Companion §4.5, §4.6): over the leaves 0, 1, 2, 3 the nodes
	(0 1) and (2 3) succeed, and the root node, the third to start, cannot be given its operands.
	Outside a transaction the reduction fails with one operation-level failure and no combining
	one, what the producers wrote remains, and the root node never ran. Inside a transaction the
	parent's handler finds both producers' writes in its attempt, and its commit publishes them.
	§27.6.10 'the consuming invocation settles as cancelled without running, the producing
	invocations keep their established outcomes, and every grant returns': every node borrows data
	read-only, the root node from the admission on (§12.6). Afterwards the ledger holds what it held
	before, and the invoker writes data, inside the transaction too."
	data := OwnedRegion create.
	lent := data allocateDuring: [ Array with: 0 ].
	range := data registerRangeOf: lent from: 1 length: 1.
	before := self footprint.
	cells := SharedStorage size: 3 initial: #none.
	self failAt: #afterChildAcceptance class: #application operation: #collectionInvoke nth: 3 during: [
		failure := [ #(1 2 3)
			parallelReduceFixed: [ :left :right |
				cells at: (left = 0 ifTrue: [ 1 ] ifFalse: [ left = 2 ifTrue: [ 2 ] ifFalse: [ 3 ] ]) put: #written.
				left + right + (lent at: 1) ]
			initial: 0
			under: (BorrowRequest readOnly: range) ]
			on: ReductionFailure
			do: [ :f | f return: f ] ].
	self assert: failure failures isEmpty.
	self assert: 1 equals: failure operationFailures size.
	self assert: #applicationExhaustion equals: failure operationFailures first reason.
	self assert: failure cancellation notNil.
	self assert: #(#written #written #none) asArray equals: ((1 to: 3) collect: [ :i | cells at: i ]) asArray.
	self assert: (self operationRecordsOf: before) equals: (self operationRecordsOf: self footprint).
	lent at: 1 put: 0.
	inside := SharedStorage size: 3 initial: #none.
	self failAt: #afterChildAcceptance class: #application operation: #collectionInvoke nth: 3 during: [
		seen := Transaction atomic: [ | caught |
			caught := [ #(1 2 3)
				parallelReduceFixed: [ :left :right |
					inside at: (left = 0 ifTrue: [ 1 ] ifFalse: [ left = 2 ifTrue: [ 2 ] ifFalse: [ 3 ] ]) put: #written.
					left + right + (lent at: 1) ]
				initial: 0
				under: (BorrowRequest readOnly: range) ]
				on: ReductionFailure
				do: [ :f | f return: f ].
			lent at: 1 put: #writtenAfterwards.
			{ caught failures size. caught operationFailures size. inside at: 1. inside at: 2. inside at: 3 } ] ].
	self assert: #(0 1 #written #written #none) asArray equals: seen.
	self assert: #(#written #written #none) asArray equals: ((1 to: 3) collect: [ :i | inside at: i ]) asArray.
	self assert: (self operationRecordsOf: before) equals: (self operationRecordsOf: self footprint).
	self assert: #writtenAfterwards equals: (lent at: 1)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testHandoffAssemblyFailureClaimsNothingAndDiscardsEveryUnit [
	<conforms: 'X-27.6.10-04'>
	<conforms: 'F-34.3-142'>
	| before var outcome after roots |
	"§27.6.10 row 4 'During transfer-result collection assembly → No partial claim; all
	unclaimed escrowed units undergo required abandonment and managed discard' (§11.9.3–11.9.5;
	ADR-018 F.5, D.4 row 4 with #collectionHandoff): every callback succeeded and published its
	unit into escrow; the allocation of the result collection fails. No unit is claimed, every
	endpoint is abandoned and released and all three escrowed units are discarded before the
	outcome is delivered: a CollectionFailure whose one operation-level failure has the reason
	resultAssemblyExhaustion, with no child failure. The same operation succeeds afterwards and
	answers the roots in input order, the invoker's to write."
	before := self footprint.
	self failAt: #duringTransferCollectionAssembly class: #application operation: #collectionHandoff during: [
		outcome := [ (1 to: 3) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ] ]
			on: CollectionFailure do: [ :e | e return: e ] ].
	after := self footprint.
	self assert: (outcome isKindOf: CollectionFailure).
	self assert: outcome failures isEmpty.
	self assert: 1 equals: outcome operationFailures size.
	self assert: #resultAssemblyExhaustion equals: outcome operationFailures first reason.
	self assert: (before at: 3) equals: (after at: 3).
	self assert: (before at: 6) equals: (after at: 6).
	self assert: (before at: 8) + 3 equals: (after at: 8).
	self assert: (self operationRecordsOf: before) equals: (self operationRecordsOf: after).
	roots := (1 to: 3) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ].
	self assert: #(1 2 3) asArray equals: (roots collect: [ :each | each at: 1 ]) asArray.
	(roots at: 1) at: 1 put: #mine.
	self assert: #mine equals: ((roots at: 1) at: 1)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testNestedLeaseReturnCompletesUnderAnInjectedProbe [
	<conforms: 'X-27.6.10-05'>
	<conforms: 'F-34.3-142'>
	| region log leases var node |
	"§27.6.10 row 5 'During nested lease return → Complete descendant-first return and
	consolidation without new bookkeeping allocation' (§27.6.8, §4.22.6; ADR-018 B.6, C.4, D.4
	row 5 with #leaseReturn): a child holding an allocation lease redelegates to a
	grandchild; the probe the runtime arrives at during the nested return fires, and the return
	is indifferent to it. The grandchild's lease returns first and consolidates into the child's
	— the child then reads the grandchild's node —, the child's returns and consolidates into
	the destination — the owner then reads both nodes, which kept their identity —, and no lease
	is left. That the return allocates nothing is the Rust companion's to prove
	(mt-conformance::lease_rows::nested_return_allocates_nothing, WS-A8)."
	region := OwnedRegion create.
	log := SharedStorage size: 2 initial: nil.
	leases := RuntimeDiagnostics ledgerCounts at: 11.
	self failAt: #duringNestedLeaseReturn class: #admission operation: #leaseReturn during: [
		node := TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ :authority |
					| growth mine grandchild |
					growth := authority allocationNamed: #growth.
					mine := growth allocateDuring: [ Array with: #child with: nil ].
					grandchild := TaskScope run: [ :inner |
						| result |
						result := inner
							fork: [ :descendant | (descendant allocationNamed: #growth) allocateDuring: [ Array with: #grandchild ] ]
							under: (AllocationRequest fromLease: growth named: #growth).
						inner join.
						result value ].
					log at: 1 put: (grandchild at: 1).
					log at: 2 put: grandchild identityHash.
					mine at: 2 put: grandchild.
					mine ]
				under: (AllocationRequest into: region named: #growth).
			scope join.
			child value ] ].
	self assert: #grandchild equals: (log at: 1).
	self assert: #child equals: (node at: 1).
	self assert: #grandchild equals: ((node at: 2) at: 1).
	self assert: (log at: 2) equals: (node at: 2) identityHash.
	self assert: leases equals: (RuntimeDiagnostics ledgerCounts at: 11)
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testScopeAggregateExhaustionDeliversTheTruncatedMinimalFailure [
	<conforms: 'X-27.6.10-07'>
	<conforms: 'F-34.3-142'>
	| var first var second |
	"§27.6.10 row 7 'During aggregate construction → Deliver a bounded, explicitly truncated
	aggregate preserving failure-over-cancellation arbitration' (§27.6.4–27.6.6, Companion §4.7;
	ADR-018 D.5, D.4 row 7 with #aggregateBuild): two forks fail and a third is cancelled by
	their failure; with the allocation of the delivered failure failing, the join signals the
	minimal ScopeFailure the scope preallocated at admission: explicitly truncated, a failure and
	not cancellation, the cancellation incorporated. A repeated join, outside the governor,
	signals that same preallocated failure again (D.5)."
	self requireFaultInjection.
	TaskScope run: [ :scope |
		scope fork: [ Error signal: 'the first fork fails' ].
		scope fork: [ Error signal: 'the second fork fails' ].
		scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
		self failAt: #duringAggregateConstruction class: #reporting operation: #aggregateBuild during: [
			first := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ] ].
		second := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ] ].
	self assert: (first isKindOf: ScopeFailure).
	self assert: #scope equals: first kind.
	self assert: first isTruncated.
	self assert: first cancellation notNil.
	self assert: second == first.
	self assert: second isTruncated
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testCollectionAggregateExhaustionDeliversTheTruncatedMinimalFailure [
	<conforms: 'X-27.6.10-07'>
	<conforms: 'F-34.3-142'>
	| var outcome |
	"§27.6.10 row 7 for a collection (§11.6; ADR-018 D.5, F.4): every callback of
	parallelCollect: fails; with the allocation of the delivered CollectionFailure failing, the
	operation delivers its preallocated minimal CollectionFailure, explicitly truncated — a
	failure, never a result or a cancellation."
	self failAt: #duringAggregateConstruction class: #reporting operation: #aggregateBuild during: [
		outcome := [ (1 to: 3) parallelCollect: [ :i | Error signal: 'callback ', i printString, ' fails' ] ]
			on: CollectionFailure do: [ :e | e return: e ] ].
	self assert: (outcome isKindOf: CollectionFailure).
	self assert: #collect equals: outcome kind.
	self assert: outcome isTruncated
]

{ #category : #tests }
ConformanceStructuredExhaustionTest >> testAForkThatCannotBeginIsAnsweredAsAFailedChild [
	<conforms: 'F-34.3-880'>
	"§10.3, §27.6.7. A fork that memory denies before its acceptance is no child: the scope still takes the
	declaration afterwards, and there is nothing to answer. One that was accepted and cannot begin has
	failed, and is answered like the others."
	self requireFaultInjection.
	TaskScope run: [ :scope |
		| var refused first var second |
		self failAt: #beforeCompoundAcceptance class: #admission operation: #scopeFork during: [
			refused := [ scope fork: [ 1 ] ] on: ResourceExhausted do: [ :e | e return: #refused ] ].
		self assert: #refused equals: refused.
		self assert: scope keepSettled == scope.
		refused := nil.
		self failAt: #beforeCompoundAcceptance class: #admission operation: #scopeFork during: [
			refused := [ scope fork: [ 1 ] ] on: ResourceExhausted do: [ :e | e return: #refused ] ].
		self assert: #refused equals: refused.
		self assert: scope nextSettled isNil.
		first := scope fork: [ 1 ].
		self assert: scope nextSettled == first.
		self failAt: #afterChildAcceptance class: #application operation: #scopeFork during: [
			second := scope fork: [ 2 ] ].
		self assert: scope nextSettled == second.
		self assert: #failed equals: second state.
		self assert: scope nextSettled isNil.
		self should: [ scope join ] raise: ScopeFailure ]
]
