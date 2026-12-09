"deepCopy in each kind of execution (slice WS-K75, the administrator's decision D180; slice WS-K73
before it). Reading suffices: an execution's deep copy copies every object of a region it may read
— what it allocates, which a structured child allocates in its invoker's region under its default
allocation lease (§4.3, §4.21), the objects of a region it owns, what a write or a read-only lease
lends it (§4.15.4–4.15.5), region 0's and the shared regions' objects —, and an object it may not
read fails the copy as a read of it fails: OwnershipError for what no authority of the caller's
admits (another execution's storage, a lease that covers only some of the object's slots, a lease
already returned), AccessSuspended for the caller's own object while it is lent (§4.15.6). Until
D180 the test was whether the caller held the object as its own (isOwnedByCaller, slice WS-K73),
which answered the objects it might only read as themselves. The observations are Symbols
(outcomeOf:, flags:), values, so that a child's or a turn's answer crosses back to the test. Level 0
has no test here: objectIsInRegion and objectIsShared are guards (the primitive table's test in
mt-interp), so a speculative attempt stops at a deep copy and the send runs inline, in the process,
as the process's case below."
Class {
	#name : #DeepCopyContextTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
DeepCopyContextTest class >> flags: someBooleans [
	"A Symbol of t and f, one per Boolean of someBooleans, in order."
	^ (someBooleans
		inject: ''
		into: [ :text :each | text , (each ifTrue: [ 't' ] ifFalse: [ 'f' ]) ]) asSymbol
]

{ #category : #support }
DeepCopyContextTest class >> freshOutcome [
	"#copied when the calling execution's deep copy of a nested collection it allocates copies the
	collection and its element, else #shared."
	| made copy |
	made := OrderedCollection with: (OrderedCollection with: 1).
	copy := made deepCopy.
	^ ((copy == made) not
		and: [ (copy first == made first) not
		and: [ copy first asArray = #(1) ] ])
			ifTrue: [ #copied ]
			ifFalse: [ #shared ]
]

{ #category : #support }
DeepCopyContextTest class >> outcomeOf: anObject [
	"How the calling execution's deep copy of an Array holding anObject treats it: #copied, #itself,
	#suspended when the copy fails with AccessSuspended (anObject the caller's own, lent), #refused
	when it fails with another OwnershipError (no authority of the caller's admits the read)."
	| copy |
	copy := [ (Array with: anObject) deepCopy ]
		on: OwnershipError
		do: [ :e | ^ (e isKindOf: AccessSuspended) ifTrue: [ #suspended ] ifFalse: [ #refused ] ].
	^ copy first == anObject ifTrue: [ #itself ] ifFalse: [ #copied ]
]

{ #category : #support }
DeepCopyContextTest class >> lendOn: anObject from: anAuthority [
	"A fork's outcomes for anObject, which the lease anAuthority names first covers, as it lends that
	lease's footprint on to a grandchild exclusively (ADR-018 B.8; a footprint descriptor is not
	captured, the lease answers it): its own before it lends; while the grandchild holds the
	sub-lease, its own and the grandchild's; and its own after returning its lease (B.6)."
	| before during after |
	before := self outcomeOf: anObject.
	during := TaskScope run: [ :scope |
		| flag grandchild mine |
		flag := SharedStorage size: 1 initial: nil.
		grandchild := scope
			fork: [
				| own |
				own := DeepCopyContextTest outcomeOf: anObject.
				[ (flag at: 1) == #looked ] whileFalse: [ Processor yield ].
				own ]
			under: (BorrowRequest exclusive: anAuthority leases first footprint).
		mine := DeepCopyContextTest outcomeOf: anObject.
		flag at: 1 put: #looked.
		scope join.
		{ mine. grandchild value } ].
	anAuthority leases first return.
	after := self outcomeOf: anObject.
	^ { before } , during , { after }
]

{ #category : #support }
DeepCopyContextTest >> waitUntil: aBlock [
	"Yield until aBlock answers true (another worker or process makes progress meanwhile)."
	1 to: 200000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #tests }
DeepCopyContextTest >> testAProcessCopiesWhatItAllocatesAndItsRegions [
	"§4.2: the test's process copies what it allocates and the objects of a region it created."
	| region made |
	self assert: #copied equals: self class freshOutcome.
	region := OwnedRegion create.
	made := region allocateDuring: [ OrderedCollection new ].
	self assert: #copied equals: (self class outcomeOf: made)
]

{ #category : #tests }
DeepCopyContextTest >> testATransactionsAttemptCopiesWhatItAllocates [
	"An object the attempt allocated is copied, and so is one older than it."
	| older |
	older := OrderedCollection with: 1.
	self assert: #copied equals: (Transaction atomic: [ DeepCopyContextTest freshOutcome ]).
	self assert: #copied equals: (Transaction atomic: [ DeepCopyContextTest outcomeOf: older ])
]

{ #category : #tests }
DeepCopyContextTest >> testATaskScopeForkCopiesWhatItAllocatesAndWhatItMayRead [
	"§4.3, ADR-018 A9.1: a fork allocates under its default allocation lease, in the test's region,
	and copies those objects; under private allocation in a region of its own, which it owns. A
	shared region's object and a region-0 object, which every execution may read, are copied in
	the fork as in the test (D180)."
	| shared zero |
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 1 ].
	zero := WeakElementFixture regionZeroArray.
	TaskScope run: [ :scope |
		| leased private sharedSeen zeroSeen |
		leased := scope fork: [ DeepCopyContextTest freshOutcome ].
		private := scope fork: [ DeepCopyContextTest freshOutcome ] under: AllocationRequest private.
		sharedSeen := scope fork: [ DeepCopyContextTest outcomeOf: shared ].
		zeroSeen := scope fork: [ DeepCopyContextTest outcomeOf: zero ].
		scope join.
		self assert: #copied equals: leased value.
		self assert: #copied equals: private value.
		self assert: #copied equals: sharedSeen value.
		self assert: #copied equals: zeroSeen value ].
	self assert: #copied equals: (self class outcomeOf: shared).
	self assert: #copied equals: (self class outcomeOf: zero)
]

{ #category : #tests }
DeepCopyContextTest >> testAForkCannotCopyItsInvokersObjectWithoutALease [
	"An object of the test's region that no lease lends the fork is not the fork's to read: its
	deep copy fails as the read does, with OwnershipError (§4.3), where until D180 the copy
	answered the object as itself, a reference to storage the fork may not touch."
	| mine seen |
	mine := OrderedCollection with: 1.
	seen := TaskScope run: [ :scope |
		| observed |
		observed := scope fork: [ DeepCopyContextTest outcomeOf: mine ].
		scope join.
		observed value ].
	self assert: #refused equals: seen.
	self assert: #copied equals: (self class outcomeOf: mine)
]

{ #category : #tests }
DeepCopyContextTest >> testAParallelCollectionsCallbacksCopyWhatTheyAllocateAndRead [
	"§11, §4.21.2: each callback of a parallel collection is a structured child with its own
	default allocation lease; a shared region's object it reads is copied too."
	| shared |
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 1 ].
	self
		assert: #(#copied #copied #copied)
		equals: ((#(1 2 3) parallelCollect: [ :each | DeepCopyContextTest freshOutcome ]) asArray).
	self
		assert: #(#copied #copied #copied)
		equals: ((#(1 2 3) parallelCollect: [ :each | DeepCopyContextTest outcomeOf: shared ]) asArray)
]

{ #category : #tests }
DeepCopyContextTest >> testAFamilyMemberCopiesWhatItAllocatesAndReads [
	"§4.21.10, ADR-020: inside Transaction atomic: a parallel collection's callbacks are the members
	of a closed-child family, each allocating under a transaction-local default lease; a deep copy
	inside a member walks inside the member's transaction."
	| shared |
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 1 ].
	self
		assert: #(#copied #copied #copied)
		equals: (Transaction atomic: [
			(#(1 2 3) parallelCollect: [ :each | DeepCopyContextTest freshOutcome ]) asArray ]).
	self
		assert: #(#copied #copied #copied)
		equals: (Transaction atomic: [
			(#(1 2 3) parallelCollect: [ :each | DeepCopyContextTest outcomeOf: shared ]) asArray ])
]

{ #category : #tests }
DeepCopyContextTest >> testAnActorsTurnAndItsForksCopyTheirObjects [
	"§14.1, §14.2: a turn copies its actor's objects and what it allocates; a fork of the turn what
	it allocates in the actor's region."
	| control actor |
	control := Actor spawn: DeepCopyActorFixture with: (ActorSpec named: 'deep copy contexts').
	actor := control reference.
	self assert: #ttt equals: (actor request: #observeTurn) value.
	self assert: #copied equals: (actor request: #observeFork) value.
	control close
]

{ #category : #tests }
DeepCopyContextTest >> testAWriteLeaseAndAReadOnlyLeaseCopyWhatTheyLend [
	"§4.15.4–4.15.5, D180: a fork that borrows a region exclusively copies its objects, and so does
	one that borrows it read-only — reading suffices —, its copy the fork's own to write."
	| region lent written read |
	region := OwnedRegion create.
	lent := region allocateDuring: [ OrderedCollection with: 1 ].
	written := TaskScope run: [ :scope |
		| observed |
		observed := scope
			fork: [ DeepCopyContextTest outcomeOf: lent ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		scope join.
		observed value ].
	read := TaskScope run: [ :scope |
		| observed |
		observed := scope
			fork: [
				| copy |
				copy := lent deepCopy.
				copy add: 2.
				Array with: (DeepCopyContextTest outcomeOf: lent) with: copy asArray with: lent size ]
			under: (BorrowRequest readOnly: region control wholeRegionFootprint).
		scope join.
		observed value ].
	self assert: #copied equals: written.
	self assert: #copied equals: read first.
	self assert: #(1 2) equals: (read at: 2).
	self assert: 1 equals: read last.
	self assert: #(1) equals: lent asArray
]

{ #category : #tests }
DeepCopyContextTest >> testAnOwnerWhoseObjectIsLentFaultsOnItsCopy [
	"The owner of storage it lent exclusively may not read it while the loan lives: its deep copy
	reaches the object and fails as the read does (AccessSuspended, §4.15.6), never answering it as
	itself; lent read-only, it reads and copies it. After the return it copies what the child
	wrote."
	| region lent holder flag copy |
	region := OwnedRegion create.
	lent := region allocateDuring: [ OrderedCollection with: 1 ].
	holder := Array with: lent.
	flag := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [
				flag at: 1 put: #holding.
				[ (flag at: 2) == #done ] whileFalse: [ Processor yield ].
				lent add: 2.
				#settled ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		self waitUntil: [ (flag at: 1) == #holding ].
		self should: [ holder deepCopy ] raise: AccessSuspended.
		self assert: #suspended equals: (self class outcomeOf: lent).
		flag at: 2 put: #done.
		scope join ].
	copy := holder deepCopy.
	self deny: copy first == lent.
	self assert: #(1 2) equals: copy first asArray.
	flag at: 1 put: nil.
	flag at: 2 put: nil.
	TaskScope run: [ :scope |
		scope
			fork: [
				flag at: 1 put: #holding.
				[ (flag at: 2) == #done ] whileFalse: [ Processor yield ].
				lent size ]
			under: (BorrowRequest readOnly: region control wholeRegionFootprint).
		self waitUntil: [ (flag at: 1) == #holding ].
		self assert: #copied equals: (self class outcomeOf: lent).
		flag at: 2 put: #done.
		scope join ]
]

{ #category : #tests }
DeepCopyContextTest >> testARangeLeaseAdmitsTheCopyOfWhatItCoversWhole [
	"ADR-018 B.4 step 4, §4.13.3: a deep copy reads an object whole (shallowCopy). A fork that
	borrows a range of an Array exclusively writes those slots, yet may not read the Array whole,
	so its deep copy fails as that read does (OwnershipError) — until D180 it answered the Array as
	itself —; one that borrows every slot copies it. A range never covers a named slot, so an object
	with one is copied under a subregion's lease, not under a lease of every indexed slot."
	| region part whole node held footprints seen |
	region := OwnedRegion create.
	part := region allocateDuring: [ Array new: 4 ].
	whole := region allocateDuring: [ Array new: 4 ].
	node := region allocateDuring: [ DeepCopyNode new: 3 ].
	held := region allocateDuring: [ DeepCopyNode new: 3 ].
	footprints := {
		region control registerRangeOf: part from: 1 length: 2.
		region control registerRangeOf: whole from: 1 length: 4.
		region control registerRangeOf: node from: 1 length: 3.
		region control registerSubregionContaining: { held } }.
	seen := TaskScope run: [ :scope |
		| observations |
		observations := {
			scope
				fork: [
					part at: 1 put: #written.
					DeepCopyContextTest outcomeOf: part ]
				under: (BorrowRequest exclusive: (footprints at: 1)).
			scope
				fork: [ DeepCopyContextTest outcomeOf: whole ]
				under: (BorrowRequest exclusive: (footprints at: 2)).
			scope
				fork: [ DeepCopyContextTest outcomeOf: node ]
				under: (BorrowRequest exclusive: (footprints at: 3)).
			scope
				fork: [ DeepCopyContextTest outcomeOf: held ]
				under: (BorrowRequest exclusive: (footprints at: 4)) }.
		scope join.
		observations collect: [ :each | each value ] ].
	self assert: #(#refused #copied #refused #copied) equals: seen.
	self assert: #written equals: (part at: 1)
]

{ #category : #tests }
DeepCopyContextTest >> testAnIssuerThatLendsOnFaultsAndAReturnedLeaseIsRefused [
	"ADR-018 B.8, B.6, ADR-019 I.1: a fork holding a region exclusively with partition delegation
	copies an object of it before it lends the region on; while a grandchild holds that sub-lease
	its own read is suspended (AccessSuspended) and the grandchild copies it; once the fork has
	returned its lease no authority of its own admits the read (OwnershipError)."
	| region lent seen |
	region := OwnedRegion create.
	lent := region allocateDuring: [ DeepCopyNode new: 2 ].
	seen := TaskScope run: [ :scope |
		| observed |
		observed := scope
			fork: [ :authority | DeepCopyContextTest lendOn: lent from: authority ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint delegation: #partition).
		scope join.
		observed value ].
	self assert: #(#copied #suspended #copied #refused) equals: seen.
	self assert: #copied equals: (self class outcomeOf: lent)
]

{ #category : #tests }
DeepCopyContextTest >> testDeepCopyTestPassesUnderTheIsolatedRunner [
	"DeepCopyTest's cases, each run as the single fork of a TaskScope of its own (TestRunner
	isolated, as an MCP run_tests runs them), all pass (the finding behind slice WS-K73)."
	| cases result |
	cases := TestRunner casesOf: (Array with: DeepCopyTest) selector: nil.
	result := TestRunner isolated runCases: cases.
	self assert: cases size equals: result runCount.
	self assert: cases size equals: result passedCount.
	self assert: 10 <= cases size
]
