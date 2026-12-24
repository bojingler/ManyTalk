"AllocationRequest and AllocationLease (spec §4.21–4.22; ADR-018 B.1, C): the request values a
structured operation's under: plan carries — descriptors, never controls, equal by their fields,
crossing into a child as values because creating one grants nothing (§4.21.2) — and what the image
observes of leases before the structured operations of WS-F3's round 2 hand them to children: a
lease is made by an acceptance only, and only a RegionControl or a live lease of its holder
selects an allocation domain. The runtime side — acceptance, fresh storage and its exclusion,
store validation and the primitive fills, runtime objects in the home region, consolidation,
quotas and exhaustion, temporary footprints — runs over the kernel image in mt-interp's
tests/allocation_leases.rs (WS-A8), which grants leases through the interpreter's acceptance API;
the corpus scenarios of the Conformance-Allocation rows arrive with fork:under: (WS-F3.6, WS-D4).
Three tests here run such scenarios: specifications of temporary footprints that their owner has
lent, operations refused after they have allocated, which charge a quota nothing, and the default
leases of a lease's children, which charge its quota."
Class {
	#name : #AllocationLeaseTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
AllocationLeaseTest >> testRequestsKeepDescriptorsAndCompareByTheirFields [
	| region a b |
	region := OwnedRegion create.
	a := AllocationRequest into: region named: #growth.
	b := AllocationRequest into: region descriptor named: #growth.
	self assert: a isValue.
	self assert: a destination == region descriptor.
	self assert: a equals: b.
	self assert: a mode isNil.
	self assert: a quota isNil.
	self assert: a source isNil.
	self deny: a = (AllocationRequest into: region named: #other).
	self deny: a = a nondelegable.
	self assert: a nondelegable isNondelegable.
	self assert: (a withQuota: 100) quota equals: 100.
	self deny: a = (a withQuota: 100).
	self assert: (a withQuota: 100) equals: (b withQuota: 100)
]

{ #category : #tests }
AllocationLeaseTest >> testRequestsGrantNothingAndCrossAsValues [
	"Creating a request reads no protected contents and grants nothing (§4.21.2): it crosses into
	an independent child as a value whose descriptor is read-only."
	| request |
	request := (AllocationRequest into: OwnedRegion create named: #growth) nondelegable.
	self assert: [ request name ] future value equals: #growth.
	self assert: [ request mode ] future value equals: #nondelegable
]

{ #category : #tests }
AllocationLeaseTest >> testRedelegationRequestsInheritTheirSourcesDestination [
	"A fromLease: request names no destination — it inherits its source's (§4.22.3) — and no
	restriction of its own: the acceptance refuses one (§4.22.2)."
	| request |
	request := AllocationRequest fromLease: nil named: #inner.
	self assert: request mode isNil.
	self assert: request destination isNil.
	self assert: request nondelegable isNondelegable
]

{ #category : #tests }
AllocationLeaseTest >> testPrivateAllocationIsAPlanElementWithoutALease [
	"§4.21.2, ADR-018 A9.2: AllocationRequest private gives an operation's children private
	allocation instead of a default allocation lease: a value without a name or a destination,
	which no restriction or quota applies to, at most once in a plan."
	| private plan |
	private := AllocationRequest private.
	self assert: private isValue.
	self assert: private isPrivate.
	self assert: private name isNil.
	self assert: private destination isNil.
	self assert: private equals: AllocationRequest private.
	self should: [ private nondelegable ] raise: InvalidArgument.
	self should: [ private withQuota: 10 ] raise: InvalidArgument.
	plan := private , (AllocationRequest into: OwnedRegion create named: #growth).
	self assert: plan allocating size equals: 2.
	self assert: (plan asStructuredPlanFor: #fork) == plan.
	self should: [ (private , private) asStructuredPlanFor: #fork ] raise: InvalidArgument
]

{ #category : #tests }
AllocationLeaseTest >> testLeasesAreMadeByAnAcceptanceOnly [
	self should: [ AllocationLease new ] raise: Error.
	self assert: (Smalltalk includesKey: #AllocationDelegationDepthExceeded) not
]

{ #category : #tests }
AllocationLeaseTest >> testOnlyAControlOrALeaseSelectsAnAllocationDomain [
	self should: [ AllocationDomain select: (Array new: 1) during: [ 3 ] ] raise: OwnershipError.
	self assert: AllocationDomain current isNil.
	"A test runs as a root process: it allocates in its own region and holds no default lease, so
	asking for one is OwnershipError, as for a child with private allocation (§4.21.4)."
	self should: [ AllocationDomain defaultLease ] raise: OwnershipError
]

{ #category : #tests }
AllocationLeaseTest >> testARequestIsAOneElementPlan [
	"ADR-013 §2: a request answers the plan holding it, which composes with others; plans holding
	equal requests are equal (CapturePlan requestKey)."
	| region request plan |
	region := OwnedRegion create.
	request := AllocationRequest into: region named: #growth.
	plan := request asCapturePlan.
	self assert: (plan isKindOf: CapturePlan).
	self assert: plan hasRequests.
	self assert: plan borrowing isEmpty.
	self assert: plan allocating size equals: 1.
	self assert: plan allocating first equals: request.
	self assert: plan equals: (AllocationRequest into: region named: #growth) asCapturePlan.
	self assert: (#(total) asCapturePlan , request) allocating size equals: 1
]

{ #category : #tests }
AllocationLeaseTest >> testAStructuredPlanNamesItsLeasesOnce [
	"ADR-018 C.1: a child finds its leases by name, so the allocation requests of one plan have
	distinct names; anything but an AllocationRequest is no allocation entry. InvalidArgument
	before any effect; independent operations refuse every request (InvalidCapture)."
	| region a b |
	region := OwnedRegion create.
	a := AllocationRequest into: region named: #growth.
	b := AllocationRequest into: region named: #other.
	self assert: ((a asCapturePlan , b) asStructuredPlanFor: #fork) allocating size equals: 2.
	self should: [ (a asCapturePlan , a) asStructuredPlanFor: #fork ] raise: InvalidArgument.
	self should: [ (CapturePlan snapshotting: nil borrowing: nil allocating: #(3)) asStructuredPlanFor: #collection ] raise: InvalidArgument.
	self should: [ a asCapturePlan asIndependentPlan ] raise: InvalidCapture
]

{ #category : #tests }
AllocationLeaseTest >> testSpecificationsAreArraysOfPairs [
	"§4.23.3, §4.23.4, §4.11.4: the specifications, and each { first. count } among them, are an Array
	or an array literal, a pair of exactly two elements. An Interval or a Point has fields and is not
	one: InvalidFootprint, and nothing is established. The indices of named slots likewise."
	| region seen |
	region := OwnedRegion create.
	seen := TaskScope run: [ :scope |
		(scope
			fork: [ :authority | | lease array link faultOf |
				lease := authority allocationNamed: #growth.
				array := lease allocateDuring: [ Array new: 8 ].
				link := lease allocateDuring: [ OrderedCollection new ].
				faultOf := [ :aBlock | [ aBlock value. #ok ] on: Error do: [ :e | e return: e class name asSymbol ] ].
				({ { 2 to: 4 }. { 2 @ 3 }. { 2 -> 3 }. { #(2 3 9) }. { #(2) }. { #() }. { #(1 2). 4 to: 5 }. 1 to: 2.
					#(2 3) -> #(5 1) } collect: [ :specifications |
						faultOf value: [ lease temporaryDisjointRangesOf: array specifications: specifications ] ])
				, ({ 1 to: 2. 1 @ 2. 1 -> 2 } collect: [ :indices |
						faultOf value: [ lease temporarySlotsOf: link indices: indices ] ])
				, { faultOf value: [ lease temporaryDisjointRangesOf: array specifications: { { 1. 2 }. #(3 2) } ].
					faultOf value: [ lease temporaryDisjointRangesOf: array specifications: #(#(5 1) #(6 1)) ].
					faultOf value: [ lease temporaryDisjointRangesOf: array specifications: #() ].
					faultOf value: [ lease temporarySlotsOf: link indices: { 1. 2 } ].
					faultOf value: [ lease temporarySlotsOf: link indices: #(1 2) ] } ]
			under: (AllocationRequest into: region named: #growth)) value ].
	self assert: 17 equals: seen size.
	1 to: 12 do: [ :i | self assert: i -> #InvalidFootprint equals: i -> (seen at: i) ].
	13 to: 17 do: [ :i | self assert: i -> #ok equals: i -> (seen at: i) ]
]

{ #category : #fixture }
AllocationLeaseTest class >> refused: aBlock [
	^ [ aBlock value. #made ] on: BoundaryViolation do: [ :e | e return: #refused ]
]

{ #category : #fixture }
AllocationLeaseTest class >> refusalsWith: aSharedBuilder [
	"Blocks for the holder of a quoted lease, each of which allocates under it and is refused after
	that. The first four copy an Array whose last element is private to the holder, which allocates
	privately outside its lease (§4.21.2): alone, in a transaction that commits, in one that aborts,
	and in a nested one that is discarded. The last two need a larger buffer for aSharedBuilder, a
	StringBuilder of a shared region: the holder, and a child of its own in its default lease."
	| private text |
	private := Array new: 10.
	private at: 10 put: (Array new: 1).
	text := 'a text that no fresh StringBuilder has room for'.
	^ { [ self refused: [ private shallowCopy ] ].
		[ Transaction atomic: [ self refused: [ private shallowCopy ] ] ].
		[ [ Transaction atomic: [ self refused: [ private shallowCopy ]. ZeroDivide signal ] ]
			on: ZeroDivide do: [ :e | e return: #refused ] ].
		[ Transaction atomic: [
			[ Transaction atomicNested: [ self refused: [ private shallowCopy ]. ZeroDivide signal ] ]
				on: ZeroDivide do: [ :e | e return: #refused ] ] ].
		[ self refused: [ aSharedBuilder nextPutAll: text ] ].
		[ TaskScope run: [ :scope |
			(scope fork: [ AllocationLeaseTest refused: [ aSharedBuilder nextPutAll: text ] ]) value ] ] }
]

{ #category : #fixture }
AllocationLeaseTest class >> chargeOf: aBlock under: aLease [
	"What aBlock answers each of ten times under aLease, whose quota is 100 words, and the outcomes
	of two allocations after that, of 100 words and of 2 more. A value, since a child answers it."
	| answers |
	answers := (1 to: 10) collect: [ :i |
		[ aLease allocateDuring: aBlock ] on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
	^ (answers asSet asArray , (#(98 0) collect: [ :size |
		[ aLease allocateDuring: [ Array new: size ]. #made ]
			on: ResourceExhausted do: [ :e | e return: #exhausted ] ])) asLiteralArray
]

{ #category : #tests }
AllocationLeaseTest >> testWhatIsRefusedAfterItsAllocationChargesNoQuota [
	"§28.2, ADR-018 C.6: a copy that is refused creates no object, so it charges the quota nothing; nor
	does the buffer of a StringBuilder that may not hold it. After ten refusals the whole quota is
	left, and not a word more: a transaction that gives its charges back does not return one twice."
	| region builder |
	region := OwnedRegion create.
	builder := SharedRegion create allocateDuring: [ StringBuilder new ].
	1 to: 6 do: [ :i |
		| seen |
		seen := TaskScope run: [ :scope |
			(scope
				fork: [ :authority |
					AllocationLeaseTest
						chargeOf: ((AllocationLeaseTest refusalsWith: builder) at: i)
						under: (authority allocationNamed: #growth) ]
				under: ((AllocationRequest into: region named: #growth) withQuota: 100)
					, AllocationRequest private) value ].
		self assert: i -> #(#refused #made #exhausted) equals: i -> seen ].
	self assert: 0 equals: builder size
]

{ #category : #tests }
AllocationLeaseTest >> testSpecificationsLentAwaySignalAccessSuspended [
	"The holder of a lease lent the specifications, or one pair of them, to a child of its own: they
	are suspended, not malformed, and it has authority over them (§4.15.6, §4.11.4)."
	| region seen |
	region := OwnedRegion create.
	seen := TaskScope run: [ :outer |
		(outer
			fork: [ :authority | | lease array own pair specifications |
				lease := authority allocationNamed: #growth.
				array := lease allocateDuring: [ Array new: 4 ].
				own := OwnedRegion create.
				pair := own allocateDuring: [ Array with: 1 with: 2 ].
				specifications := own allocateDuring: [ Array with: pair ].
				{ specifications. pair } collect: [ :lent |
					TaskScope run: [ :inner | | asked answer |
						asked := lent == pair ifTrue: [ #askedPair ] ifFalse: [ #askedAll ].
						inner
							fork: [ Checkpoint await: asked. nil ]
							under: (BorrowRequest exclusive:
								(own registerSubregionContaining: (Array with: lent))).
						answer := [
							lease
								temporaryDisjointRangesOf: array
								specifications: (lent == pair
									ifTrue: [ Array with: pair ]
									ifFalse: [ specifications ]).
							#ok ]
							on: OwnershipError, InvalidFootprint
							do: [ :e | e return: e class name asSymbol ].
						Checkpoint reach: asked.
						answer ] ] ]
			under: (AllocationRequest into: region named: #growth)) value ].
	self assert: #(#AccessSuspended #AccessSuspended) asArray equals: seen
]

{ #category : #tests }
AllocationLeaseTest >> testARegistrationIsNoTemporaryFootprint [
	"ADR-018 C.7: only an allocation lease's holder establishes temporary footprints; a
	registration is not one and is not released (InvalidFootprint)."
	| region array registration |
	region := OwnedRegion create.
	array := region allocateDuring: [ Array new: 4 ].
	registration := region registerRangeOf: array from: 1 length: 2.
	self deny: registration isTemporary.
	self deny: registration isSlot.
	self should: [ registration release ] raise: InvalidFootprint.
	self assert: registration isValid
]

{ #category : #fixture }
AllocationLeaseTest class >> allocationsOf: aKind [
	"How many objects of aKind the running process allocates before its quota refuses one, at most
	200: Arrays of 10 words, Associations of 4, copies of an Array of 5, which it allocates before
	them; two header words are counted with each."
	| original |
	original := aKind = #copy ifTrue: [ Array new: 3 ] ifFalse: [ nil ].
	1 to: 200 do: [ :i |
		[ aKind = #array ifTrue: [ Array new: 8 ].
		aKind = #association ifTrue: [ 1 -> 2 ].
		aKind = #copy ifTrue: [ original shallowCopy ] ]
			on: ResourceExhausted
			do: [ :e | ^ i - 1 ] ].
	^ 200
]

{ #category : #fixture }
AllocationLeaseTest class >> allocationsOf: aKind depth: anInteger [
	"allocationsOf: aKind in a child anInteger generations below the running process."
	anInteger = 0 ifTrue: [ ^ self allocationsOf: aKind ].
	^ TaskScope run: [ :scope |
		(scope fork: [ AllocationLeaseTest allocationsOf: aKind depth: anInteger - 1 ]) value ]
]

{ #category : #tests }
AllocationLeaseTest >> testAQuotaCoversTheDefaultLeasesBeneathIt [
	"§27.6.3, §4.22.2 (ADR-018 A9.3, C.6): under a lease with a quota of 100 words a child allocates
	in a default lease beneath it, and the child's child beneath that one. Both charge the one quota,
	refused where the holder itself would be, and leave the holder nothing. The suite's runs with
	--low-latency ask this of small objects that would otherwise be local (ADR-037 B.1)."
	| region |
	region := OwnedRegion create.
	#(#(#array 10) #(#association 25) #(#copy 19)) do: [ :each |
		0 to: 2 do: [ :depth |
			| seen |
			seen := TaskScope run: [ :scope |
				(scope
					fork: [ :authority | | lease made |
						lease := authority allocationNamed: #growth.
						made := lease allocateDuring: [
							AllocationLeaseTest allocationsOf: (each at: 1) depth: depth ].
						(Array
							with: made
							with: ([ lease allocateDuring: [ Array new: 0 ]. #made ]
								on: ResourceExhausted
								do: [ :e | e return: #exhausted ])) asLiteralArray ]
					under: ((AllocationRequest into: region named: #growth) withQuota: 100)) value ].
			self
				assert: (Array with: (each at: 1) with: depth with: (each at: 2) with: #exhausted)
				equals: (Array with: (each at: 1) with: depth with: (seen at: 1) with: (seen at: 2)) ] ]
]
