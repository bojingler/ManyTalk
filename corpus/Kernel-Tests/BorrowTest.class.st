"Borrowing (spec §4.11, §4.13.4, §4.15–4.16; ADR-018 B; WS-A6): what a program reaches of
grants and borrows. The footprints an owner lends — a whole region and the cells of a shared
storage — are descriptors that grant nothing and cross boundaries; they are no registrations.
The lease handles are made by acceptance only. The borrows themselves — owners suspended through
retained aliases, holders admitted, per-slot range checks, the structural refusals of C.8, the
shared-storage marks and the mandatory return — are exercised by mt-interp's executor tests over
this image and by Conformance-Borrowing. What is lent stays registered, however deep in unions of unions
(§4.13.5).

Here too: a shared storage lent on (§4.15.2, §4.15.4–4.15.6, §4.16.1; ADR-018's amendment on
sub-leases of a storage). The holder of an exclusive borrow of a storage lends it on, exclusively or
read-only. Of the nested holders the innermost alone reaches the cells, and each return gives them
back to the next one outside, not to everybody: the others are admitted when the outermost borrow
has returned. The steps are ordered by checkpoints: whoever changes the holders awaits the accesses
of everybody at the step before."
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

{ #category : #lending }
BorrowTest class >> hold: someFlags [
	"A borrower's body: says that it has begun, and goes on until it is let go."
	someFlags at: 1 put: true.
	[ someFlags at: 2 ] whileFalse: [ Processor yield ]
]

{ #category : #lending }
BorrowTest class >> while: aFootprint isLentDo: aBlock [
	"What aBlock answers while a child has borrowed aFootprint exclusively."
	| flags |
	flags := SharedStorage size: 2 initial: false.
	^ TaskScope run: [ :scope |
		scope fork: [ BorrowTest hold: flags ] under: (BorrowRequest exclusive: aFootprint).
		[ flags at: 1 ] whileFalse: [ Processor yield ].
		aBlock ensure: [ flags at: 2 put: true ] ]
]

{ #category : #tests }
BorrowTest >> testWhatIsLentInAUnionOfUnionsStaysRegistered [
	"§4.13.5, §4.13.4: unregister: ends no registration that a live loan depends on, a range or a subregion of
	an owned or a shared region, through one to four unions, one in the other, and neither one that is
	empty. After the return both registrations are ended by the same messages."
	#(range subregion) do: [ :kind |
		{ OwnedRegion. SharedRegion } do: [ :class |
			#(1 2 3 4) do: [ :depth | | region object lent union attempts |
				region := class create.
				object := region allocateDuring: [ Array new: 4 ].
				lent := kind == #range
					ifTrue: [
						{ region control registerRangeOf: object from: 2 length: 2.
						region control registerRangeOf: object from: 1 length: 0 } ]
					ifFalse: [
						{ region control registerSubregionContaining: { object }.
						region control registerSubregionContaining: #() } ].
				union := (2 to: depth)
					inject: (FootprintDescriptor unionOf: lent)
					into: [ :inner :each | FootprintDescriptor unionOf: { inner } ].
				attempts := BorrowTest while: union isLentDo: [
					lent collect: [ :each |
						[ region control unregister: each. #ended ] on: Error do: [ :e | e return: e class name ] ] ].
				self
					assert: #(BorrowConflict BorrowConflict) asArray = attempts asArray
					description: kind , ' in ' , depth printString , ' unions, ' , class name , ': ' , attempts printString.
				self assert: union isValid.
				lent do: [ :each | region control unregister: each ].
				self deny: (lent anySatisfy: [ :each | each isValid ]).
				self deny: union isValid ] ] ]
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
	self assert: #() asArray equals: region grants asArray.
	self assert: (RuntimeDiagnostics leases isKindOf: Array).
	counts := RuntimeDiagnostics ledgerCounts.
	self assert: 17 equals: counts size.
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

{ #category : #lending }
BorrowTest class >> accessTo: aStorage [
	"What the running process may do with aStorage: 'read/write', each #ok or the name of the
	OwnershipError it signals."
	^ ((self faultOf: [ aStorage at: 1 ]) , '/' , (self faultOf: [ aStorage at: 2 put: 1 ])) asSymbol
]

{ #category : #lending }
BorrowTest class >> faultOf: aBlock [
	^ [ aBlock value. #ok ] on: OwnershipError do: [ :e | e return: e class name asSymbol ]
]

{ #category : #lending }
BorrowTest class >> arrivalsAt: aSymbol [
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #lending }
BorrowTest class >> partiesAt: aStep [
	"Who accesses the storage at step aStep of lendInThreeLevels:footprint:log:."
	^ #(#(#task #manager #outer)
		#(#task #manager #outer #middle)
		#(#task #manager #outer #middle #inner)
		#(#task #manager #outer #middle #inner)
		#(#task #manager #outer #middle #reader)
		#(#task #manager #outer #middle #reader)
		#(#task #manager #outer #middle)
		#(#task #manager #outer)) at: aStep
]

{ #category : #lending }
BorrowTest class >> begin: aStep [
	"The holders of step aStep stand: everybody may try the storage."
	Checkpoint reach: ('step' , aStep printString) asSymbol
]

{ #category : #lending }
BorrowTest class >> try: aStorage at: aStep as: aParty log: aLog [
	Checkpoint await: ('step' , aStep printString) asSymbol.
	aLog at: aStep - 1 * 6 + (#(#task #manager #outer #middle #inner #reader) indexOf: aParty) put: (self accessTo: aStorage).
	Checkpoint reach: ('tried' , aStep printString , aParty) asSymbol
]

{ #category : #lending }
BorrowTest class >> end: aStep [
	"Everybody has tried the storage at step aStep."
	(self partiesAt: aStep) do: [ :each | Checkpoint await: ('tried' , aStep printString , each) asSymbol ]
]

{ #category : #lending }
BorrowTest class >> outer: anAuthority holds: aStorage log: aLog [
	"Step 1: the storage is lent once. Steps 2 to 6: it is lent on to the middle holder. Step 7: the
	middle one has returned it. Step 8: nobody holds it."
	self begin: 1.
	self try: aStorage at: 1 as: #outer log: aLog.
	self end: 1.
	TaskScope run: [ :scope |
		scope
			fork: [ :mine | self middle: mine holds: aStorage log: aLog ]
			under: (BorrowRequest exclusive: anAuthority leases first footprint delegation: #partition).
		2 to: 7 do: [ :step | self try: aStorage at: step as: #outer log: aLog ] ].
	self end: 7.
	anAuthority leases first return.
	self begin: 8.
	self try: aStorage at: 8 as: #outer log: aLog
]

{ #category : #lending }
BorrowTest class >> middle: anAuthority holds: aStorage log: aLog [
	"Step 3: lent on exclusively. Step 4: returned. Step 5: lent on read-only. Step 6: returned."
	self begin: 2.
	self try: aStorage at: 2 as: #middle log: aLog.
	self end: 2.
	self lend: (BorrowRequest exclusive: anAuthority leases first footprint) of: aStorage to: #inner at: 3 log: aLog.
	self lend: (BorrowRequest readOnly: anAuthority leases first footprint) of: aStorage to: #reader at: 5 log: aLog.
	anAuthority leases first return.
	self begin: 7.
	self try: aStorage at: 7 as: #middle log: aLog
]

{ #category : #lending }
BorrowTest class >> lend: aBorrowRequest of: aStorage to: aParty at: aStep log: aLog [
	TaskScope run: [ :scope |
		scope
			fork: [ :mine |
				self begin: aStep.
				self try: aStorage at: aStep as: aParty log: aLog.
				self end: aStep.
				mine leases first return.
				self begin: aStep + 1.
				self try: aStorage at: aStep + 1 as: aParty log: aLog ]
			under: aBorrowRequest.
		self try: aStorage at: aStep as: #middle log: aLog.
		self try: aStorage at: aStep + 1 as: #middle log: aLog ].
	self end: aStep + 1
]

{ #category : #tests }
BorrowTest >> testAStorageLentOnInThreeLevelsIsReachedByItsInnermostHolderAlone [
	"§4.15.4: an exclusive lease authorizes reads and writes within its footprint, and while it is
	active the issuer's authority and the shared references are suspended; §4.15.5: under a read-only
	one nobody writes; §4.16.1: a return restores the issuer's authority. Every holder, the manager
	and an independent task read and write at every step."
	| control storage log none all table |
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	log := SharedStorage size: 48 initial: nil.
	Task execute: [ 1 to: 8 do: [ :step | BorrowTest try: storage at: step as: #task log: log ] ].
	TaskScope run: [ :scope |
		scope
			fork: [ :mine | BorrowTest outer: mine holds: storage log: log ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition).
		1 to: 8 do: [ :step | BorrowTest try: storage at: step as: #manager log: log ] ].
	BorrowTest end: 8.
	none := #'AccessSuspended/AccessSuspended'.
	all := #'ok/ok'.
	table := {
		{ none. none. all. nil. nil. nil }.
		{ none. none. none. all. nil. nil }.
		{ none. none. none. none. all. nil }.
		{ none. none. none. all. none. nil }.
		{ none. none. none. #'ok/AccessSuspended'. nil. #'ok/AccessSuspended' }.
		{ none. none. none. all. nil. none }.
		{ none. none. all. none. nil. nil }.
		{ all. all. all. nil. nil. nil } }.
	1 to: 8 do: [ :step |
		self
			assert: { step. table at: step }
			equals: { step. ((1 to: 6) collect: [ :i | log at: step - 1 * 6 + i ]) asArray } ]
]

{ #category : #tests }
BorrowTest >> testAWaitingWriteOfAStorageLentOnWaitsForTheOuterReturn [
	"§4.14.2, §4.15.6: a waiting access waits until no borrow suspends it. One waiter begins while the
	sub-lease is live, another after its return, which wakes nobody, since the outer borrow suspends
	both; neither writes before that returns, and then they write in the order in which they began to
	wait."
	| control storage log |
	control := SharedStorage managedSize: 1 initial: #new.
	storage := control readWrite.
	log := SharedStorage size: 3 initial: nil.
	#(#first #second) do: [ :each |
		Task execute: [
			Checkpoint await: (each , 'Waits') asSymbol.
			log at: (each == #first ifTrue: [ 2 ] ifFalse: [ 3 ]) put: (BorrowTest faultOf: [ storage awaitAt: 1 put: each ]).
			Checkpoint reach: #waiterWrote ] ].
	TaskScope run: [ :outer |
		outer
			fork: [ :mine | | seen |
				TaskScope run: [ :inner |
					inner
						fork: [ :theirs |
							storage at: 1 put: #inner.
							Checkpoint reach: #firstWaits.
							BorrowTest awaitArrivals: 1.
							theirs leases first return.
							nil ]
						under: (BorrowRequest exclusive: mine leases first footprint) ].
				Checkpoint reach: #secondWaits.
				BorrowTest awaitArrivals: 2.
				seen := storage at: 1.
				storage at: 1 put: #outer.
				log at: 1 put: seen ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition) ].
	[ (BorrowTest arrivalsAt: #waiterWrote) = 2 ] whileFalse: [ Processor yield ].
	self assert: #(#inner #ok #ok) asArray equals: ((1 to: 3) collect: [ :i | log at: i ]) asArray.
	self assert: #second equals: (storage at: 1)
]

{ #category : #lending }
BorrowTest class >> awaitArrivals: aNumber [
	"Until waiting accesses arrived aNumber times where they park, #awaitParked, or one of them has
	written. Each arrives there once: a return wakes an access only when no borrow suspends it any
	more."
	[ (self arrivalsAt: #awaitParked) >= aNumber or: [ (self arrivalsAt: #waiterWrote) > 0 ] ]
		whileFalse: [ Processor yield ]
]

{ #category : #tests }
BorrowTest >> testAStorageLentToAClosedChildComesBackToItsHolderAlone [
	"§4.15.4, §4.16.4: the holder of an exclusive borrow writes the storage in a transaction, in
	place, and lends it to a closed child. When the child has returned it, the borrow still suspends
	everybody else, who would otherwise read what the transaction has not committed."
	| control storage log |
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	log := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :mine | | footprint |
				footprint := mine leases first footprint.
				Transaction atomic: [
					storage at: 1 put: #tentative.
					#(1) parallelDo: [ :i | i ] under: (BorrowRequest exclusiveEach: { footprint }).
					Checkpoint reach: #childReturned.
					Checkpoint await: #managerTried ].
				log at: 1 put: (storage at: 1) ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition).
		Checkpoint await: #childReturned.
		log at: 2 put: (BorrowTest accessTo: storage).
		Checkpoint reach: #managerTried ].
	self assert: #tentative equals: (log at: 1).
	self assert: #'AccessSuspended/AccessSuspended' equals: (log at: 2)
]

{ #category : #tests }
BorrowTest >> testAStorageLentOnBetweenClosedChildrenStaysLent [
	"§4.16.5, §4.16.6: a closed child holds a storage exclusively and lends it on to a closed child of
	its own. After the inner return an access from outside still waits for the outer one."
	| control storage footprint |
	control := SharedStorage managedSize: 1 initial: 0.
	storage := control readWrite.
	footprint := control footprint.
	Task execute: [
		Checkpoint await: #innerReturned.
		storage at: 1 put: #outside.
		Checkpoint reach: #waiterWrote ].
	Transaction atomic: [
		#(1)
			parallelDo: [ :i |
				#(1)
					parallelDo: [ :j | storage at: 1 put: #inner ]
					under: (BorrowRequest exclusiveEach: { footprint }).
				Checkpoint reach: #innerReturned.
				BorrowTest awaitArrivals: 1.
				(BorrowTest arrivalsAt: #waiterWrote) > 0 ifTrue: [ Checkpoint reach: #wroteUnderTheBorrow ] ]
			under: (BorrowRequest mode: #exclusive footprint: { footprint } delegation: #partition assignment: #each) ].
	[ (BorrowTest arrivalsAt: #waiterWrote) = 1 ] whileFalse: [ Processor yield ].
	self assert: 0 equals: (BorrowTest arrivalsAt: #wroteUnderTheBorrow)
]
