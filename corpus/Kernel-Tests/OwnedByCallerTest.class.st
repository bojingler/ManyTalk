"isOwnedByCaller and deepCopy in each kind of execution (slice WS-K73; D174 (3)). An execution
holds an identity object as its own — and deepCopy copies it as a referent — by the kind of its
authority: a region it owns, its process's or its actor's during a turn (§4.2, §14.1), even while
a grant suspends it; its fresh storage, which a structured child allocates in its invoker's region
under its default allocation lease (§4.3, §4.21); an object a write lease of its context covers
whole (§4.15.4), even while the holder lends it on, but not under a lease of some of its slots or
once the lease has returned. Until the slice the test was domain ownership alone, so a TaskScope
fork, a parallel collection's callback and a member of a transaction's family had their own new
objects answered as themselves, and DeepCopyTest failed 7 of its 9 cases under TestRunner
isolated, which runs each test as such a fork (an MCP run_tests). The observations are Symbols of
t and f (flags:), values, so that a child's or a turn's answer crosses back to the test. Level 0
has no test here: objectIsOwned is a guard (the primitive table's test in mt-interp), so a
speculative attempt stops at it and the send runs inline, in the process, as the process's case
below."
Class {
	#name : #OwnedByCallerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
OwnedByCallerTest class >> flags: someBooleans [
	"A Symbol of t and f, one per Boolean of someBooleans, in order."
	^ (someBooleans
		inject: ''
		into: [ :text :each | text , (each ifTrue: [ 't' ] ifFalse: [ 'f' ]) ]) asSymbol
]

{ #category : #support }
OwnedByCallerTest class >> freshObservation [
	"A nested collection the calling execution allocates, observed: #ttt when it holds the
	collection and its element as its own and a deep copy copies the element."
	| made copy |
	made := OrderedCollection with: (OrderedCollection with: 1).
	copy := made deepCopy.
	^ self flags: (Array
		with: made isOwnedByCaller
		with: made first isOwnedByCaller
		with: ((copy first == made first) not and: [ copy first asArray = #(1) ]))
]

{ #category : #support }
OwnedByCallerTest class >> observationOf: anObject [
	"#tt when the calling execution holds anObject as its own and a deep copy of an Array holding
	it copies it, #ff when it is answered as itself."
	| copy |
	copy := (Array with: anObject) deepCopy.
	^ self flags: (Array with: anObject isOwnedByCaller with: (copy first == anObject) not)
]

{ #category : #support }
OwnedByCallerTest class >> lendOn: anObject from: anAuthority [
	"A fork's flags for anObject, which the lease anAuthority names first covers, as it lends that
	lease's footprint on to a grandchild exclusively (ADR-018 B.8; a footprint descriptor is not
	captured, the lease answers it): whether it holds anObject before it lends; while the
	grandchild holds the sub-lease, whether it still holds anObject, whether its read is suspended
	(AccessSuspended, §4.15.6) and whether the grandchild holds it; and whether it holds anObject
	after returning its own lease (B.6)."
	| before during after |
	before := anObject isOwnedByCaller.
	during := TaskScope run: [ :scope |
		| flag grandchild mine suspended |
		flag := SharedStorage size: 1 initial: nil.
		grandchild := scope
			fork: [
				| own |
				own := anObject isOwnedByCaller.
				[ (flag at: 1) == #looked ] whileFalse: [ Processor yield ].
				own ]
			under: (BorrowRequest exclusive: anAuthority leases first footprint).
		mine := anObject isOwnedByCaller.
		suspended := [ anObject basicAt: 1. false ] on: AccessSuspended do: [ :e | e return: true ].
		flag at: 1 put: #looked.
		scope join.
		{ mine. suspended. grandchild value } ].
	anAuthority leases first return.
	after := anObject isOwnedByCaller.
	^ self flags: { before } , during , { after }
]

{ #category : #support }
OwnedByCallerTest >> waitUntil: aBlock [
	"Yield until aBlock answers true (another worker or process makes progress meanwhile)."
	1 to: 200000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #tests }
OwnedByCallerTest >> testAProcessHoldsWhatItAllocatesAndItsRegions [
	"§4.2: the test's process holds what it allocates and the objects of a region it created."
	| region made |
	self assert: #ttt equals: self class freshObservation.
	region := OwnedRegion create.
	made := region allocateDuring: [ OrderedCollection new ].
	self assert: #tt equals: (self class observationOf: made)
]

{ #category : #tests }
OwnedByCallerTest >> testATransactionsAttemptHoldsWhatItAllocates [
	"An object the attempt allocated is the caller's (D174 (3)), and so is one older than it."
	| older |
	older := OrderedCollection with: 1.
	self assert: #ttt equals: (Transaction atomic: [ OwnedByCallerTest freshObservation ]).
	self assert: #tt equals: (Transaction atomic: [ OwnedByCallerTest observationOf: older ])
]

{ #category : #tests }
OwnedByCallerTest >> testATaskScopeForkHoldsWhatItAllocates [
	"§4.3, ADR-018 A9.1: a fork allocates under its default allocation lease, in the test's region,
	and holds those objects as its own; under private allocation in a region of its own, which it
	owns. A shared region's object is nobody's own, in the fork as in the test (§4.14.5)."
	| shared |
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 1 ].
	TaskScope run: [ :scope |
		| leased private sharedSeen |
		leased := scope fork: [ OwnedByCallerTest freshObservation ].
		private := scope fork: [ OwnedByCallerTest freshObservation ] under: AllocationRequest private.
		sharedSeen := scope fork: [ OwnedByCallerTest observationOf: shared ].
		scope join.
		self assert: #ttt equals: leased value.
		self assert: #ttt equals: private value.
		self assert: #ff equals: sharedSeen value ].
	self assert: #ff equals: (self class observationOf: shared)
]

{ #category : #tests }
OwnedByCallerTest >> testAParallelCollectionsCallbacksHoldWhatTheyAllocate [
	"§11, §4.21.2: each callback of a parallel collection is a structured child with its own
	default allocation lease."
	self
		assert: #(#ttt #ttt #ttt)
		equals: ((#(1 2 3) parallelCollect: [ :each | OwnedByCallerTest freshObservation ]) asArray)
]

{ #category : #tests }
OwnedByCallerTest >> testAFamilyMemberHoldsWhatItAllocates [
	"§4.21.10, ADR-020: inside Transaction atomic: a parallel collection's callbacks are the members
	of a closed-child family, each allocating under a transaction-local default lease."
	self
		assert: #(#ttt #ttt #ttt)
		equals: (Transaction atomic: [
			(#(1 2 3) parallelCollect: [ :each | OwnedByCallerTest freshObservation ]) asArray ])
]

{ #category : #tests }
OwnedByCallerTest >> testAnActorsTurnAndItsForksHoldTheirObjects [
	"§14.1, §14.2: a turn holds its actor's objects and what it allocates; a fork of the turn what
	it allocates in the actor's region."
	| control actor |
	control := Actor spawn: OwnedByCallerActorFixture with: (ActorSpec named: 'owned by caller').
	actor := control reference.
	self assert: #tttt equals: (actor request: #observeTurn) value.
	self assert: #ttt equals: (actor request: #observeFork) value.
	control close
]

{ #category : #tests }
OwnedByCallerTest >> testAWriteLeaseHoldsWhatItCoversAndAReadOnlyLeaseNothing [
	"§4.15.4–4.15.5: a fork that borrows a region exclusively holds its objects as its own and
	deep-copies them; one that borrows it read-only reads them and answers them as themselves."
	| region lent written read |
	region := OwnedRegion create.
	lent := region allocateDuring: [ OrderedCollection with: 1 ].
	written := TaskScope run: [ :scope |
		| observed |
		observed := scope
			fork: [ OwnedByCallerTest observationOf: lent ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		scope join.
		observed value ].
	read := TaskScope run: [ :scope |
		| observed |
		observed := scope
			fork: [ Array with: (OwnedByCallerTest observationOf: lent) with: lent first ]
			under: (BorrowRequest readOnly: region control wholeRegionFootprint).
		scope join.
		observed value ].
	self assert: #tt equals: written.
	self assert: #ff equals: read first.
	self assert: 1 equals: read last
]

{ #category : #tests }
OwnedByCallerTest >> testAnOwnerWhoseObjectIsLentStillHoldsItAndItsCopyFaults [
	"The owner keeps holding storage it lent as its own: lent exclusively, its deep copy reaches the
	object and faults on the read (AccessSuspended, §4.15.6), never answering it as itself, which
	would share a mutable object with the copy once the loan returns; lent read-only, it reads and
	copies it. After the return it copies what the child wrote."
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
		self assert: lent isOwnedByCaller.
		self should: [ holder deepCopy ] raise: AccessSuspended.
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
		self assert: #tt equals: (self class observationOf: lent).
		flag at: 2 put: #done.
		scope join ]
]

{ #category : #tests }
OwnedByCallerTest >> testARangeLeaseHoldsAnObjectOnlyWhenItCoversItWhole [
	"ADR-018 B.4 step 4, §4.13.3: a fork that borrows a range of an Array exclusively writes those
	slots, yet the Array is not its own and its deep copy answers it as itself; one that borrows
	every slot holds it and copies it. A range never covers a named slot, so an object with one is
	its borrower's under a subregion's lease, not under a lease of every indexed slot."
	| region part whole node held footprints seen |
	region := OwnedRegion create.
	part := region allocateDuring: [ Array new: 4 ].
	whole := region allocateDuring: [ Array new: 4 ].
	node := region allocateDuring: [ OwnedByCallerNode new: 3 ].
	held := region allocateDuring: [ OwnedByCallerNode new: 3 ].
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
					OwnedByCallerTest observationOf: part ]
				under: (BorrowRequest exclusive: (footprints at: 1)).
			scope
				fork: [ OwnedByCallerTest observationOf: whole ]
				under: (BorrowRequest exclusive: (footprints at: 2)).
			scope
				fork: [ OwnedByCallerTest observationOf: node ]
				under: (BorrowRequest exclusive: (footprints at: 3)).
			scope
				fork: [ OwnedByCallerTest observationOf: held ]
				under: (BorrowRequest exclusive: (footprints at: 4)) }.
		scope join.
		observations collect: [ :each | each value ] ].
	self assert: #(#ff #tt #ff #tt) equals: seen.
	self assert: #written equals: (part at: 1)
]

{ #category : #tests }
OwnedByCallerTest >> testAnIssuerHoldsWhatItLendsOnAndAReturnedLeaseNothing [
	"ADR-018 B.8, B.6, ADR-019 I.1: a fork holding a region exclusively with partition delegation
	holds an object of it before it lends the region on, and while a grandchild holds that sub-lease
	— its own read suspended, its authority not gone —, as the grandchild does; once the fork has
	returned its lease it holds nothing, though its ChildAuthority still names the lease."
	| region lent seen |
	region := OwnedRegion create.
	lent := region allocateDuring: [ OwnedByCallerNode new: 2 ].
	seen := TaskScope run: [ :scope |
		| observed |
		observed := scope
			fork: [ :authority | OwnedByCallerTest lendOn: lent from: authority ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint delegation: #partition).
		scope join.
		observed value ].
	self assert: #ttttf equals: seen.
	self assert: lent isOwnedByCaller
]

{ #category : #tests }
OwnedByCallerTest >> testDeepCopyTestPassesUnderTheIsolatedRunner [
	"The finding behind the slice: DeepCopyTest's cases, each run as the single fork of a TaskScope
	of its own (TestRunner isolated, as an MCP run_tests runs them), all pass."
	| cases result |
	cases := TestRunner casesOf: (Array with: DeepCopyTest) selector: nil.
	result := TestRunner isolated runCases: cases.
	self assert: cases size equals: result runCount.
	self assert: cases size equals: result passedCount.
	self assert: 9 <= cases size
]
