"Borrowing (spec §4.11, §4.13.4, §4.15–4.16; ADR-018 B; WS-A6): what a program reaches of
grants and borrows. The footprints an owner lends — a whole region and the cells of a shared
storage — are descriptors that grant nothing and cross boundaries; they are no registrations.
The lease handles are made by acceptance only. The borrows themselves — owners suspended through
retained aliases, holders admitted, per-slot range checks, the structural refusals of C.8, the
shared-storage marks and the mandatory return — are exercised by mt-interp's executor tests over
this image until TaskScope fork:under: and the parallel collections accept plans with requests
(ADR-018 N, round 2), when Conformance-Borrowing takes them over."
Class {
	#name : #BorrowTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
BorrowTest >> testWholeRegionFootprintCoversTheRegionAndIsNoRegistration [
	"ADR-018 B.3, §4.13.4: the owner's footprint of its whole region; no registration list holds
	it and unregister: refuses it, so it stays valid while the region lives."
	| region footprint |
	region := OwnedRegion create.
	footprint := region control wholeRegionFootprint.
	self assert: #region equals: footprint kind.
	self assert: footprint isWholeRegion.
	self assert: footprint isValid.
	self assert: footprint region == region descriptor.
	self assert: footprint target isNil.
	self deny: (region registeredFootprints includes: footprint).
	self should: [ region unregister: footprint ] raise: InvalidFootprint.
	self assert: footprint isValid.
	self deny: region control wholeRegionFootprint == footprint
]

{ #category : #tests }
BorrowTest >> testSharedStorageFootprintIsTheManagersOverEveryCell [
	"ADR-018 B.5: the manager's footprint of every cell; its target is a read-only reference,
	which reads and refuses writes like any other; its region is nil."
	| control footprint |
	control := SharedStorage managedSize: 2 initial: 0.
	footprint := control footprint.
	self assert: #sharedStorage equals: footprint kind.
	self assert: footprint isSharedStorage.
	self assert: footprint isValid.
	self assert: footprint region isNil.
	self assert: footprint target isReadOnly.
	self assert: 0 equals: (footprint target at: 2).
	self should: [ footprint target at: 1 put: 1 ] raise: OwnershipError.
	control readWrite at: 1 put: 5.
	self assert: 5 equals: (footprint target at: 1)
]

{ #category : #tests }
BorrowTest >> testFootprintsGrantNothingAndCrossBoundaries [
	"§4.11.2, §7.5: a descriptor identifies storage and grants nothing, so it crosses into a
	child; the region it names stays its owner's."
	| region footprint storageFootprint |
	region := OwnedRegion create.
	footprint := region control wholeRegionFootprint.
	storageFootprint := (SharedStorage managedSize: 1 initial: 7) footprint.
	self assert: #region equals: [ footprint kind ] future value.
	self assert: 7 equals: [ storageFootprint target at: 1 ] future value.
	self assert: [ storageFootprint isValid ] future value
]

{ #category : #tests }
BorrowTest >> testBorrowRequestsAreValuesKeyedByTheirFields [
	"ADR-018 B.1: a request records its footprint, mode, delegation and assignment and grants
	nothing; equal fields are equal requests, a descriptor contributing its identity (§1.4)."
	| region footprint other |
	region := OwnedRegion create.
	footprint := region control wholeRegionFootprint.
	other := region control wholeRegionFootprint.
	self assert: (BorrowRequest exclusive: footprint) equals: (BorrowRequest exclusive: footprint).
	self assert: (BorrowRequest exclusive: footprint) hash equals: (BorrowRequest exclusive: footprint) hash.
	self deny: (BorrowRequest exclusive: footprint) = (BorrowRequest readOnly: footprint).
	self deny: (BorrowRequest exclusive: footprint) = (BorrowRequest exclusive: other).
	self deny: (BorrowRequest exclusive: footprint) = (BorrowRequest exclusive: footprint delegation: #partition).
	self assert: #partition equals: (BorrowRequest readOnly: footprint delegation: #partition) delegation.
	self assert: #each equals: (BorrowRequest exclusiveEach: { footprint. other }) assignment.
	self assert: #sequential equals: (BorrowRequest sequential: footprint) assignment.
	self assert: (BorrowRequest sequential: footprint) isExclusive.
	self assert: (BorrowRequest readOnly: footprint) isCompleted
]

{ #category : #tests }
BorrowTest >> testPlansHoldingEqualRequestsAreEqual [
	"ADR-018 B.1 (ADR-013 open question 3): the requests of a plan are part of its value key, in
	plan order; the builder's borrow messages answer the plan of the constructors."
	| region footprint built |
	region := OwnedRegion create.
	footprint := region control wholeRegionFootprint.
	built := CapturePlan build: [ :plan | plan snapshot: #total; readOnly: footprint; exclusiveEach: { footprint } ].
	self
		assert: (CapturePlan
			snapshotting: #(total)
			borrowing: { BorrowRequest readOnly: footprint. BorrowRequest exclusiveEach: { footprint } }
			allocating: nil)
		equals: built.
	self assert: 2 equals: built borrowing size.
	self deny: built = (CapturePlan
		snapshotting: #(total)
		borrowing: { BorrowRequest exclusiveEach: { footprint }. BorrowRequest readOnly: footprint }
		allocating: nil).
	self assert: (CapturePlan snapshotting: nil borrowing: { BorrowRequest exclusive: footprint } allocating: nil)
		equals: (CapturePlan build: [ :plan | plan exclusive: footprint ]).
	self assert: (CapturePlan build: [ :plan | plan sequential: footprint ]) hasRequests.
	self should: [ CapturePlan build: [ :plan | plan borrow: #notARequest ] ] raise: InvalidArgument
]

{ #category : #tests }
BorrowTest >> testStructuredPlansTakeTheAssignmentsOfTheirOperation [
	"ADR-018 B.7: exclusiveEach: is refused by a single fork, sequential: by every operation but
	a collection; an independent operation refuses any request (ADR-013)."
	| footprint each sequential |
	footprint := OwnedRegion create control wholeRegionFootprint.
	each := CapturePlan build: [ :plan | plan exclusiveEach: { footprint } ].
	sequential := CapturePlan build: [ :plan | plan sequential: footprint ].
	self assert: each equals: (each asStructuredPlanFor: #forkAll).
	self assert: each equals: (each asStructuredPlanFor: #collection).
	self should: [ each asStructuredPlanFor: #fork ] raise: InvalidArgument.
	self assert: sequential equals: (sequential asStructuredPlanFor: #collection).
	self should: [ sequential asStructuredPlanFor: #forkAll ] raise: InvalidArgument.
	self should: [ sequential asStructuredPlanFor: #fork ] raise: InvalidArgument.
	self should: [ (sequential , sequential) asStructuredPlanFor: #collection ] raise: InvalidArgument.
	self should: [ each asStructuredPlanFor: #detached ] raise: InvalidArgument.
	self should: [ each asIndependentPlan ] raise: InvalidCapture
]

{ #category : #tests }
BorrowTest >> testRequestsArePlansAndCellsAreNeverBorrowed [
	"ADR-013 §2: a request answers the one-element plan that holds it, so it composes with a
	snapshot. ADR-018 B.9 (§6.8.5): a borrowing entry naming a lexical cell — the cell's name in
	the borrowing facet, or a request over a Symbol — is InvalidCapture before acceptance."
	| footprint request plan |
	footprint := OwnedRegion create control wholeRegionFootprint.
	request := BorrowRequest exclusive: footprint.
	self assert: (CapturePlan snapshotting: nil borrowing: { request } allocating: nil) equals: request asCapturePlan.
	plan := #(total) asCapturePlan , request.
	self assert: #(#total) equals: plan snapshotting.
	self assert: { request } equals: plan borrowing.
	self assert: plan equals: (plan asStructuredPlanFor: #fork).
	self should: [ (CapturePlan snapshotting: nil borrowing: #(box) allocating: nil) asStructuredPlanFor: #fork ] raise: InvalidCapture.
	self should: [ (BorrowRequest exclusive: #box) asCapturePlan asStructuredPlanFor: #fork ] raise: InvalidCapture.
	self should: [ (BorrowRequest exclusiveEach: { footprint. #box }) asCapturePlan asStructuredPlanFor: #forkAll ] raise: InvalidCapture.
	self should: [ (CapturePlan snapshotting: nil borrowing: { 3 } allocating: nil) asStructuredPlanFor: #fork ] raise: InvalidArgument
]

{ #category : #tests }
BorrowTest >> testGrantsAndLeaseDiagnosticsAnswerTheLiveOnes [
	"ADR-018 K: an owner inspects the ordinary grants lent from its region — none while nothing
	is lent —; the diagnostics list the live leases and the ledger counts them."
	| region counts |
	region := OwnedRegion create.
	self assert: #() equals: region grants asArray.
	self assert: (RuntimeDiagnostics leases isKindOf: Array).
	counts := RuntimeDiagnostics ledgerCounts.
	self assert: 15 equals: counts size.
	self assert: RuntimeDiagnostics leases size equals: (counts at: 11).
	self assert: (counts at: 12) > 0
]

{ #category : #tests }
BorrowTest >> testLeaseHandlesAreMadeByAcceptanceOnly [
	"ADR-018 B.2: a BorrowLease or an AllocationLease is the handle of an accepted plan's lease,
	never created directly."
	self should: [ BorrowLease new ] raise: Error.
	self should: [ AllocationLease new ] raise: Error
]

{ #category : #support }
BorrowTest >> millisecondsWithoutPausesToRun: aBlock [
	"The wall-clock milliseconds aBlock takes, less the collections' pauses inside it (ADR-021
	E.1's counters: a GC-stress run collects inside the block)."
	| started pausesBefore |
	started := SystemClock monotonicMillis.
	pausesBefore := RuntimeDiagnostics collections at: 2.
	aBlock value.
	^ SystemClock monotonicMillis - started - (RuntimeDiagnostics collections at: 2) + pausesBefore
]

{ #category : #tests }
BorrowTest >> testTenThousandRangeRegistrationsAreQuick [
	<runsAlone>
	"ADR-021 E.4 (e), slice WS-A11.1: registering a range costs O(log n) over the region's sorted
	index of valid ranges — M4 walked every registration of the region, 3.5 s for 2 000 and over
	80 s for 10 000 registrations —, so 10 000 registrations of one object take about ten times
	what 1 000 of another object of the same region took before them, never the hundred times of
	the quadratic walk: the bound is twenty times, with a floor of half a second that is the
	generous bound of a release build, the collections' pauses subtracted so that a GC-stress run
	of a debug build measures the registrations and not the collector. §4.13.4's disjointness
	test still refuses an overlap."
	| region small large thousand tenThousand |
	region := OwnedRegion create.
	small := region allocateDuring: [ Array new: 1000 ].
	large := region allocateDuring: [ Array new: 10000 ].
	thousand := self millisecondsWithoutPausesToRun: [ 1 to: 1000 do: [ :i | region registerRangeOf: small from: i length: 1 ] ].
	tenThousand := self millisecondsWithoutPausesToRun: [ 1 to: 10000 do: [ :i | region registerRangeOf: large from: i length: 1 ] ].
	self assert: 11000 equals: region registeredFootprints size.
	self
		assert: tenThousand < ((20 * thousand) max: 500)
		description: '10 000 range registrations took ' , tenThousand printString , ' ms after 1 000 took ' , thousand printString , ' ms'.
	self should: [ region registerRangeOf: large from: 5000 length: 2 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: large from: 1 length: 10000 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: small from: 1000 length: 1 ] raise: InvalidFootprint.
	self assert: 11000 equals: region registeredFootprints size
]

{ #category : #tests }
BorrowTest >> testLeaseDiagnosticsNameTheLeasesRegionByKindAndDiagnosticId [
	"ADR-021 D.7, slice WS-A11.1: a lease record names its region's kind and diagnostic id — the
	number RegionDescriptor >> regionId answers, never an address — in its eighth and ninth
	elements; a child's read-only borrow of a range of this process's region is a lease over a
	#process region."
	| region array footprint rows mine |
	region := OwnedRegion create.
	array := region allocateDuring: [ Array new: 4 ].
	footprint := region registerRangeOf: array from: 1 length: 2.
	rows := TaskScope run: [ :scope | | result |
		result := scope fork: [ RuntimeDiagnostics leases ] under: (BorrowRequest readOnly: footprint).
		scope join.
		result value ].
	mine := rows select: [ :each | (each at: 9) = region descriptor regionId ].
	self assert: 1 equals: mine size.
	self assert: 9 equals: mine first size.
	self assert: #readOnly equals: (mine first at: 1).
	self assert: #range equals: (mine first at: 6).
	self assert: #process equals: (mine first at: 8).
	self assert: (mine first at: 9) isInteger
]
