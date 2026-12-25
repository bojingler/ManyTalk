"The §34.3 'Delegated allocation' rows of stage 4 (spec §4.21; ADR-018 B.4 step 5, C.1–C.4, A9,
M.1): a child that grows its owner's graph borrows the receiving slot and allocates — by default
under its default allocation lease in the owner's selected domain (§4.3), here under an explicit
lease into the owner's region (§4.21.1, §4.21.11). Every test builds the owner's graph in an
explicit OwnedRegion (ConformanceAllocationCase >> ownerGraphIn:slots:), registers the receiving
slot as a range footprint and forks the child inside TaskScope run: under one plan (ADR-013): a
BorrowRequest, an AllocationRequest, or a CapturePlan holding both (slotPlanFor:into:), with
AllocationRequest private where the child must allocate privately (privateSlotPlanFor:into:).

- F-34.3-092: a borrowed slot without allocation delegation — the child asked for private
  allocation — refuses a child-private node before the store (BoundaryViolation, the slot
  unchanged; uncaught, the child fails typed).
- F-34.3-093: a node allocated under the lease belongs to the destination from allocation on:
  after the return the owner holds the very same node (identity, identity hash) under ordinary
  ownership, and its fresh Array is a member of the region.
- F-34.3-094: synchronous constructors inherit the selected lease (a whole fresh graph installs),
  an independent future does not, a nested explicit selection is not overridden.
- F-34.3-202 (F-34.3-095 withdrawn): allocations before and after allocateDuring: follow the
  child's default allocation lease, so they install into the owner's slot too; F-34.3-205: under
  private allocation a child-private result fails the child, and a fresh one reaches the owner.
- F-34.3-096: under private allocation, a constructor that would retain a child-private
  reference in a fresh node is refused before the store, and so is a primitive fill
  (shallowCopy, ADR-018 C.3).
- F-34.3-097, F-34.3-547: an ineligible allocation request (a duplicate name, a region the issuer
  does not own, a shared region) establishes nothing — no child, no borrow, no lease, no record — and the scope stays open;
  an atomic forkAll:under: plan accepts no child either (Companion §4.3).
- F-34.3-098 and F-34.3-099 (interleavings ownerReadsInstalledFreshNode and
  siblingReadsInstalledFreshNode): once the child returned its slot borrow (#leaseReturned) but
  not its lease, the owner, and a sibling with a read-only borrow of the slot, read the installed
  reference and fault on the node's contents (§4.21.5, §4.21.7) — the owner with
  AccessSuspended, its authority over its region suspended by the live lease, the sibling with
  OwnershipError, having none (ADR-019 I.1).
- F-34.3-100: a read-only whole-region grant forbids growth into the region, an exclusive one
  admits it for its own holder only (§4.21.6; BorrowConflict for a live grant, B.3 step 1).
- F-34.3-101: failure and cancellation after an insertion keep the inserted node (§4.21.8).
- F-34.3-104 (interleaving cancelledChildHoldsLeaseInCleanup): a child cancelled by a failing
  sibling keeps its allocation lease through its ensure: block; the owner faults on the fresh
  node (AccessSuspended) until the cleanup ends and the lease returns (§4.21.3, §4.21.8,
  §4.16.2).
- F-34.3-507 to F-34.3-509, F-34.3-511 to F-34.3-514: what the child needs in order to run stays
  where it works (§4.21.4): a block over its mutable cell and its own storage, the exception of a
  message not understood and one the program constructs are made in a body of the lease without a
  rejected store, and outlast it; storing a block or a context into an allocation of the lease is
  refused, a safe callable is stored, an exception is judged as a reference to the child's own
  domain.
- F-34.3-516, F-34.3-517: a reference to a default allocation is stored under an explicit lease of
  the same ownership domain, whatever it holds, and refused under one that leads into another
  domain.
- F-34.3-609: a copy made under a lease is accepted with all its fields or not at all (§28.2).

Written by WS-D4 (round 1) as skeletons, which run since WS-F3.6 (ADR-018 N); the last three items
with 0.10.0's specification. The explicit return is ConformanceAllocationLeaseReturnTest's."
Class {
	#name : #ConformanceAllocationLeaseTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #fixtures }
ConformanceAllocationLeaseTest >> slotPlanFor: aFootprint into: aRegion [
	"The plan of a child that grows the owner's graph: an exclusive borrow of the receiving slot
	aFootprint and an allocation lease named #growth into aRegion, accepted with the child or not
	at all (§4.21.3, §4.21.11; ADR-013: the one under: argument)."
	^ CapturePlan
		snapshotting: nil
		borrowing: { BorrowRequest exclusive: aFootprint }
		allocating: { AllocationRequest into: aRegion named: #growth }
]

{ #category : #fixtures }
ConformanceAllocationLeaseTest >> privateSlotPlanFor: aFootprint into: aRegion [
	"slotPlanFor:into: with private allocation (§4.21.2; ADR-018 A9.2): outside its lease the child
	allocates in its own process-owned region, so what it allocates there is child-private."
	^ CapturePlan
		snapshotting: nil
		borrowing: { BorrowRequest exclusive: aFootprint }
		allocating: { AllocationRequest into: aRegion named: #growth. AllocationRequest private }
]

{ #category : #diagnostics }
ConformanceAllocationLeaseTest >> admissionCounts [
	"What an admission establishes, from RuntimeDiagnostics ledgerCounts (ADR-018 J): { children.
	endpoints. leases. scopes. temporaryFootprints }. The region counts are left out: retirement is
	batched (ADR-018 G.3), so they may change while nothing is admitted."
	| counts |
	counts := self ledgerFootprint.
	^ { counts at: 1. counts at: 3. counts at: 11. counts at: 13. counts at: 15 }
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testBorrowedSlotRefusesAChildPrivateNode [
	<conforms: 'F-34.3-092'>
	| region parent slots footprint log |
	"§34.3 'borrowing a slot without allocation delegation rejecting insertion of a child-private
	object'; §4.21.1 ('Ordinary borrowing authorizes access to existing storage. It does not
	authorize allocating storage owned by the lender'), §4.21.7; ADR-018 B.4 step 5: a write
	admitted by the borrow is validated for the domain that owns the target before the store. The
	child, holding only an exclusive borrow of slot 1, allocates a node in its own domain: storing
	it is BoundaryViolation and the slot stays nil; an immediate is stored; slot 2, not lent, is
	OwnershipError. After the join the owner reads its slots. The child asks for private allocation
	(§4.21.2): under its default allocation lease the node would belong to the owner's domain and
	install (F-34.3-202)."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 2.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		| writer |
		writer := scope
			fork: [
				| private |
				private := ConformanceGraphNode payload: #private.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: private ]) in: log.
				ConformanceAllocationCase logEntry: (slots at: 1) in: log.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: 42 ]) in: log.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 2 put: 7 ]) in: log.
				#written ]
			under: (BorrowRequest exclusive: footprint) , AllocationRequest private.
		scope join.
		self assert: #written equals: writer value ].
	self assert: { #BoundaryViolation. nil. #ok. #OwnershipError } equals: (self entriesOf: log).
	self assert: 42 equals: (slots at: 1).
	self assert: (slots at: 2) isNil
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnUncaughtStoreViolationFailsTheChild [
	<conforms: 'F-34.3-092'>
	| region parent slots footprint |
	"§4.21.11: 'Selecting private allocation instead causes Node new to allocate in the child's own
	process-owned region. The resulting store is not thereby admissible'; §10.3, §10.5; ADR-018
	E.7. The same insertion left uncaught fails the child with a typed BoundaryViolation: the join
	delivers a ScopeFailure with that one entry, the child's result handle signals NoResult
	(failed), and the slot was never written."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	TaskScope run: [ :scope |
		| writer failure |
		writer := scope
			fork: [ slots at: 1 put: (ConformanceGraphNode payload: #private). #stored ]
			under: (BorrowRequest exclusive: footprint) , AllocationRequest private.
		failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
		self assert: failure notNil.
		self assert: 1 equals: failure failures size.
		self assert: #BoundaryViolation equals: failure failures first tag.
		self assert: ([ writer value. false ] on: NoResult do: [ :e | e return: e isFailed ]) ].
	self assert: (slots at: 1) isNil
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testDelegatedAllocationKeepsDestinationOwnershipAndIdentity [
	<conforms: 'F-34.3-093'>
	| region destination parent slots footprint log result |
	"§34.3 'delegated allocation preserving destination ownership and stable object identity';
	§4.21.5 ('belongs to the destination region from allocation onward; has ordinary
	identity-object semantics'), §4.21.9 ('Return does not change object identity, region
	membership, or ownership'); ADR-018 C.2, C.4. The child allocates a node (with a fresh child
	Array) under its lease, installs it into the borrowed slot and answers it. After settlement
	the owner holds the very node: the result is the installed object, its identity hash is the
	one the child logged, the owner reads and writes it under ordinary ownership, the lease's
	destination was the owner's region, and the fresh Array is a member of that region (a range
	of it registers, as in Conformance-Ownership)."
	region := OwnedRegion create.
	destination := region descriptor.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	result := TaskScope run: [ :scope |
		| grower |
		grower := scope
			fork: [ :authority |
				| lease node |
				lease := authority allocationNamed: #growth.
				node := lease allocateDuring: [ ConformanceGraphNode payload: #grown children: 2 ].
				slots at: 1 put: node.
				ConformanceAllocationCase logEntry: node identityHash in: log.
				ConformanceAllocationCase logEntry: lease destination == destination in: log.
				node ]
			under: (self slotPlanFor: footprint into: region).
		scope join.
		grower value ].
	self assert: result == (slots at: 1).
	self assert: (self entriesOf: log) first equals: result identityHash.
	self assert: (self entriesOf: log) last.
	self assert: #grown equals: result payload.
	result payload: #ownerWrites.
	self assert: #ownerWrites equals: result payload.
	self assert: 2 equals: result children size.
	self shouldnt: [ region registerRangeOf: result children from: 1 length: 2 ] raise: InvalidFootprint
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testSynchronousConstructorsInheritTheLeaseDomain [
	<conforms: 'F-34.3-094'>
	| region parent slots footprint log |
	"§34.3 'synchronous constructor calls inheriting the selected allocation domain'; §4.21.4
	('The binding applies to ordinary synchronous calls made during the body; does not extend into
	independently created children; does not override an explicitly selected alternative
	allocation domain'); ADR-018 C.2 ('every allocation in the block — constructors included'). In
	the lease's body AllocationDomain current is the lease and a constructor builds a node, an
	Array and three child nodes, every one destination-owned, so the whole graph installs into the
	borrowed slot; a future created there allocates in its own domain (no selection); a region the
	child selects explicitly inside the body wins, so what it allocates there is refused by the
	slot (BoundaryViolation)."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority |
				| lease own node foreign |
				lease := authority allocationNamed: #growth.
				own := OwnedRegion create.
				node := lease allocateDuring: [
					ConformanceAllocationCase logEntry: AllocationDomain current == lease in: log.
					ConformanceAllocationCase logEntry: [ AllocationDomain current isNil ] future value in: log.
					ConformanceGraphNode payload: #built children: 3 ].
				foreign := lease allocateDuring: [ own allocateDuring: [ Array new: 1 ] ].
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: foreign ]) in: log.
				slots at: 1 put: node.
				#built ]
			under: (self slotPlanFor: footprint into: region).
		scope join.
		self assert: #built equals: builder value ].
	self assert: { true. true. #BoundaryViolation } equals: (self entriesOf: log).
	self assert: #built equals: (slots at: 1) payload.
	self assert: #(1 2 3) asArray equals: ((slots at: 1) children collect: [ :each | each payload ]).
	self shouldnt: [ region registerRangeOf: (slots at: 1) children from: 1 length: 3 ] raise: InvalidFootprint
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAllocationsOutsideTheLeaseFollowTheDefaultLease [
	<conforms: 'F-34.3-202'>
	| region parent slots footprint log |
	"§34.3 'allocations outside an explicit lease binding following the child's default allocation
	lease'; §4.3 ('Outside that explicit allocation-domain binding, the child continues to allocate
	under its default allocation lease'), §4.21.4, §4.21.5; ADR-018 A9.1. The child allocates an
	Array before allocateDuring:, one inside and one after: it writes its own two as usual, and
	the slot takes each of the three in turn — the owner's selected domain, the destination of the
	child's default lease, is the owner's domain, as the explicit lease's region is —; the owner
	then writes what the slot holds. Under private allocation the same two would be refused
	(F-34.3-205)."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		| storer |
		storer := scope
			fork: [ :authority |
				| lease before fresh after |
				lease := authority allocationNamed: #growth.
				before := Array new: 1.
				fresh := lease allocateDuring: [ Array new: 1 ].
				after := Array new: 1.
				before at: 1 put: #mine.
				after at: 1 put: #mine.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: before ]) in: log.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: after ]) in: log.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: fresh ]) in: log.
				#stored ]
			under: (self slotPlanFor: footprint into: region).
		scope join.
		self assert: #stored equals: storer value ].
	self assert: #(#ok #ok #ok) asArray equals: (self entriesOf: log).
	(slots at: 1) at: 1 put: #ownerWrites.
	self assert: #ownerWrites equals: ((slots at: 1) at: 1)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAChildPrivateResultFailsTheChildAndAFreshOnePasses [
	<conforms: 'F-34.3-205'>
	| region |
	"§34.3 'private allocation keeping a child's allocations in its own process-owned region';
	§4.3, §4.21.2, §4.21.9 ('References to surviving destination-owned allocations may be
	delivered to the invoking execution after settlement under the ordinary structured-result
	rules'), §10.3, §11.4; ADR-018 E.7, A9.2, B.4 validate_result. A child with private allocation
	that holds a lease but answers an Array it allocated outside allocateDuring: fails with a typed
	BoundaryViolation (NoResult, failed); a child answering an Array allocated under its lease
	hands it to the owner, who writes it and finds it a member of the destination region."
	region := OwnedRegion create.
	TaskScope run: [ :scope |
		| leaker failure |
		leaker := scope
			fork: [ :authority |
				(authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #fresh ].
				Array with: #childPrivate ]
			under: (AllocationRequest into: region named: #growth) , AllocationRequest private.
		failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
		self assert: 1 equals: failure failures size.
		self assert: #BoundaryViolation equals: failure failures first tag.
		self assert: ([ leaker value. false ] on: NoResult do: [ :e | e return: e isFailed ]) ].
	TaskScope run: [ :scope |
		| grower fresh |
		grower := scope
			fork: [ :authority | (authority allocationNamed: #growth) allocateDuring: [ Array with: #fresh ] ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		fresh := grower value.
		self assert: #fresh equals: (fresh at: 1).
		fresh at: 1 put: #ownerWrites.
		self assert: #ownerWrites equals: (fresh at: 1).
		self shouldnt: [ region registerRangeOf: fresh from: 1 length: 1 ] raise: InvalidFootprint ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAConstructorCannotRetainChildPrivateStorage [
	<conforms: 'F-34.3-096'>
	| region parent slots footprint log |
	"§34.3 'constructor attempts to retain child-private references being rejected before the
	invalid store'; §4.21.7 ('Constructors executed under delegated allocation remain subject to
	these rules. A constructor cannot silently retain child-private storage in a parent-owned
	result'); ADR-018 B.4 step 5, C.3. The child allocates privately outside its explicit lease
	(§4.21.2). Under the lease, ConformanceGraphNode payload:keeping: with a child-private Array
	signals BoundaryViolation at its link: store; a fresh node's link: of the same Array is refused
	and the link stays nil (before the store); the node without it installs and reaches the owner
	with an empty link."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		| installer |
		installer := scope
			fork: [ :authority |
				| lease private node |
				lease := authority allocationNamed: #growth.
				private := Array with: #childPrivate.
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [ lease allocateDuring: [ ConformanceGraphNode payload: #wrapper keeping: private ] ])
					in: log.
				node := lease allocateDuring: [ ConformanceGraphNode payload: #wrapper ].
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node link: private ]) in: log.
				ConformanceAllocationCase logEntry: node link in: log.
				slots at: 1 put: node.
				#installed ]
			under: (self privateSlotPlanFor: footprint into: region).
		scope join.
		self assert: #installed equals: installer value ].
	self assert: { #BoundaryViolation. #BoundaryViolation. nil } equals: (self entriesOf: log).
	self assert: #wrapper equals: (slots at: 1) payload.
	self assert: (slots at: 1) link isNil
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testPrimitiveFillsUnderALeaseValidateWhatTheyStore [
	<conforms: 'F-34.3-096'>
	| region parent slots footprint log |
	"§4.21.7; ADR-018 C.3 (the amendment of ADR-002's trusted-write rule): a primitive that fills
	storage allocated under a live fresh subdivision validates each reference it stores for the
	destination's domain. The child allocates privately outside its explicit lease (§4.21.2).
	Under the lease, a shallowCopy of a child-private Array holding a child-private Array is
	refused (BoundaryViolation); a shallowCopy of an Array of immediates and Symbols fills and
	installs, and the owner reads it."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		| filler |
		filler := scope
			fork: [ :authority |
				| lease holder values copy |
				lease := authority allocationNamed: #growth.
				holder := Array with: (Array with: #childPrivate).
				values := Array with: 1 with: #two.
				ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ lease allocateDuring: [ holder shallowCopy ] ]) in: log.
				copy := lease allocateDuring: [ values shallowCopy ].
				slots at: 1 put: copy.
				#filled ]
			under: (self privateSlotPlanFor: footprint into: region).
		scope join.
		self assert: #filled equals: filler value ].
	self assert: #(#BoundaryViolation) asArray equals: (self entriesOf: log).
	self assert: 1 equals: ((slots at: 1) at: 1).
	self assert: #two equals: ((slots at: 1) at: 2)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testACopyUnderALeaseIsAcceptedWholeOrNotAtAll [
	<conforms: 'F-34.3-609'>
	| region parent slots footprint log |
	"§28.2, step 3; §4.21.7: the first field of the receiver would be admitted, the last refers to storage
	that the child owns privately. The copy fails as the store of that field would and answers no
	object; the lease admits the copies made before and after it. ManyTalk has no enumeration (§28.4)
	that could yield the storage of the one that failed."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 2.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 2.
	log := self newLog.
	TaskScope run: [ :scope |
		| copier |
		copier := scope
			fork: [ :authority |
				| lease receiver var answered |
				lease := authority allocationNamed: #growth.
				receiver := ConformanceGraphNode payload: #first.
				slots at: 1 put: (lease allocateDuring: [ receiver shallowCopy ]).
				receiver link: (Array with: #childPrivate).
				answered := #nothing.
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [ answered := lease allocateDuring: [ receiver shallowCopy ] ])
					in: log.
				ConformanceAllocationCase logEntry: answered in: log.
				receiver link: nil.
				slots at: 2 put: (lease allocateDuring: [ receiver shallowCopy ]).
				#copied ]
			under: (self privateSlotPlanFor: footprint into: region).
		scope join.
		self assert: #copied equals: copier value ].
	self assert: #(#BoundaryViolation #nothing) asArray equals: (self entriesOf: log).
	slots do: [ :each |
		self assert: each class == ConformanceGraphNode.
		self assert: #first equals: each payload.
		self assert: each link isNil ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnIneligibleAllocationRequestEstablishesNothing [
	<conforms: 'F-34.3-097'>
	<conforms: 'F-34.3-547'>
	| region parent slots footprint log foreign shared |
	"§34.3 'allocation-lease establishment failing without partially accepting children or
	borrows'; §4.21.2, §4.21.3 ('Failure or cancellation before acceptance establishes no child,
	borrow, or allocation lease'); Companion §4.2; ADR-018 B.3 step 1, C.1. One plan borrows the
	slot and asks for a lease: with two leases named #growth it is InvalidArgument, into a region
	another process created OwnershipError (the issuer has no allocation authority there), and into a
	shared region OwnershipError too (§34.3 'an explicit allocation request naming a shared region
	failing before acceptance, establishing no child, borrow, or lease'; §4.21.2), selected or not.
	Either way the block never runs, the admission counts are unchanged, the owner still writes the
	slot (no borrow took effect), and the scope stays open: a valid fork afterwards is accepted."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	foreign := [ OwnedRegion create descriptor ] future value.
	shared := SharedRegion create.
	TaskScope run: [ :scope |
		| before duplicate stranger inShared selected accepted |
		before := self admissionCounts.
		duplicate := [
			scope
				fork: [ :authority | ConformanceAllocationCase logEntry: #ran in: log. #ran ]
				under: (CapturePlan
					snapshotting: nil
					borrowing: { BorrowRequest exclusive: footprint }
					allocating: { AllocationRequest into: region named: #growth. AllocationRequest into: region named: #growth }).
			#accepted ] on: InvalidArgument do: [ :e | e return: #InvalidArgument ].
		stranger := [
			scope
				fork: [ :authority | ConformanceAllocationCase logEntry: #ran in: log. #ran ]
				under: (CapturePlan
					snapshotting: nil
					borrowing: { BorrowRequest exclusive: footprint }
					allocating: { AllocationRequest into: foreign named: #growth }).
			#accepted ] on: OwnershipError do: [ :e | e return: #OwnershipError ].
		inShared := [ :plan |
			ConformanceAllocationCase faultOf: [
				scope fork: [ :authority | ConformanceAllocationCase logEntry: #ran in: log. #ran ] under: plan ] ].
		selected := CapturePlan
			snapshotting: nil
			borrowing: { BorrowRequest exclusive: footprint }
			allocating: { AllocationRequest into: shared named: #growth }.
		self assert: #InvalidArgument equals: duplicate.
		self assert: #OwnershipError equals: stranger.
		self assert: #OwnershipError equals: (inShared value: selected).
		self assert: #OwnershipError equals: (shared allocateDuring: [ inShared value: selected ]).
		self assert: before equals: self admissionCounts.
		self assert: (self entriesOf: log) isEmpty.
		slots at: 1 put: #ownerWrites.
		self assert: #ownerWrites equals: (slots at: 1).
		accepted := scope
			fork: [ :authority | ConformanceAllocationCase logEntry: #ran in: log. #ran ]
			under: (self slotPlanFor: footprint into: region).
		scope join.
		self assert: #ran equals: accepted value ].
	self assert: #(#ran) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnAtomicPlanWithAnIneligibleLeaseAcceptsNoChild [
	<conforms: 'F-34.3-097'>
	| region parent slots ranges log foreign |
	"§4.16.3, §4.21.3; Companion §4.3 ('no child from that plan; no lease from that plan; no
	callback execution'); ADR-018 B.7. forkAll:under: with a disjoint plan of the two slots and a
	lease per child into a region the issuer does not own: OwnershipError before acceptance;
	neither block runs, the admission counts are unchanged, and the owner writes both slots."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 2.
	slots := parent children.
	ranges := region registerDisjointRanges: { { slots. 1. 1 }. { slots. 2. 1 } }.
	log := self newLog.
	foreign := [ OwnedRegion create descriptor ] future value.
	TaskScope run: [ :scope |
		| before refusal |
		before := self admissionCounts.
		refusal := [
			scope
				forkAll: {
					[ :authority | ConformanceAllocationCase logEntry: #first in: log. #first ].
					[ :authority | ConformanceAllocationCase logEntry: #second in: log. #second ] }
				under: (CapturePlan
					snapshotting: nil
					borrowing: { BorrowRequest exclusiveEach: ranges }
					allocating: { AllocationRequest into: foreign named: #growth }).
			#accepted ] on: OwnershipError do: [ :e | e return: #OwnershipError ].
		self assert: #OwnershipError equals: refusal.
		self assert: before equals: self admissionCounts.
		scope join ].
	self assert: (self entriesOf: log) isEmpty.
	slots at: 1 put: #first.
	slots at: 2 put: #second.
	self assert: #first equals: (slots at: 1).
	self assert: #second equals: (slots at: 2)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testOwnerReadsAnInstalledFreshNodeButNotItsContents [
	<conforms: 'F-34.3-098'>
	| region parent slots footprint script |
	"§34.3 'fresh-storage exclusions remaining effective through retained aliases'; §4.21.5 ('the
	issuer does not gain access merely because it owns the destination region'), §4.21.7
	('Installing the reference does not return the fresh-storage grant. An execution permitted to
	read an installed reference may therefore still lack authority to access its referent until
	settlement'); ADR-018 B.4 step 2, C.2. Order ownerReadsInstalledFreshNode: the child installs a
	fresh node into the borrowed slot and returns the slot borrow explicitly (#leaseReturned, its
	first arrival there), keeping its allocation lease; the owner, held until then, reads the
	installed reference from its own slot and faults reading and writing the node
	(AccessSuspended: the owner's authority over its region is present, the live lease suspends
	it; ADR-019 I.1); released, the child settles, its lease returns, and the owner reads the very
	node."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	script := ScheduleScript named: #ownerReadsInstalledFreshNode.
	script checkpoint: #leaseReturned for: 'installer098' occurrence: 1.
	script checkpoint: #ownerLooks.
	script checkpoint: #ownerLooked.
	script checkpoint: #installerResumes for: 'installer098'.
	script order: #leaseReturned before: #ownerLooks.
	script order: #ownerLooks before: #ownerLooked.
	script order: #ownerLooked before: #installerResumes.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| installer seen |
			installer := scope
				fork: [ :authority |
					| node |
					Processor activeProcess name: 'installer098'.
					node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #fresh ].
					slots at: 1 put: node.
					authority leases first return.
					Checkpoint reach: #installerResumes.
					#installed ]
				under: (self slotPlanFor: footprint into: region).
			Checkpoint reach: #ownerLooks.
			seen := slots at: 1.
			self assert: (seen isKindOf: ConformanceGraphNode).
			self assert: #AccessSuspended equals: (self class faultOf: [ seen payload ]).
			self assert: #AccessSuspended equals: (self class faultOf: [ seen payload: #ownerWrites ]).
			Checkpoint reach: #ownerLooked.
			scope join.
			self assert: #installed equals: installer value.
			self assert: seen == (slots at: 1).
			self assert: #fresh equals: seen payload ] ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testSiblingReadsAnInstalledFreshNodeButNotItsContents [
	<conforms: 'F-34.3-099'>
	| region parent slots footprint log script |
	"§34.3 'disjoint children receiving distinct fresh-storage footprints'; §4.21.5 ('another
	child does not gain access merely because its allocations have the same destination owner'),
	§4.21.6 ('For disjoint plans, each child's fresh allocations are distinct by construction');
	ADR-018 C.1, C.2. Order siblingReadsInstalledFreshNode: the installer installs a fresh node and
	returns its slot borrow (#leaseReturned), keeping its lease; only then the owner forks a
	sibling with a read-only borrow of the same slot, which reads the installed reference and
	faults on the node (OwnershipError) while the installer is held; released, both settle and the
	owner reads the node."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	script := ScheduleScript named: #siblingReadsInstalledFreshNode.
	script checkpoint: #leaseReturned for: 'installer099' occurrence: 1.
	script checkpoint: #readerForks.
	script checkpoint: #readerLooked for: 'reader099'.
	script checkpoint: #installerResumes for: 'installer099'.
	script order: #leaseReturned before: #readerForks.
	script order: #readerLooked before: #installerResumes.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| installer reader |
			installer := scope
				fork: [ :authority |
					| node |
					Processor activeProcess name: 'installer099'.
					node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #fresh ].
					slots at: 1 put: node.
					authority leases first return.
					Checkpoint reach: #installerResumes.
					#installed ]
				under: (self slotPlanFor: footprint into: region).
			Checkpoint reach: #readerForks.
			reader := scope
				fork: [
					| seen |
					Processor activeProcess name: 'reader099'.
					seen := slots at: 1.
					ConformanceAllocationCase logEntry: (seen isNil ifTrue: [ #empty ] ifFalse: [ #installed ]) in: log.
					ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ seen payload ]) in: log.
					Checkpoint reach: #readerLooked.
					#read ]
				under: (BorrowRequest readOnly: footprint).
			scope join.
			self assert: #installed equals: installer value.
			self assert: #read equals: reader value ] ].
	self assert: #(#installed #OwnershipError) asArray equals: (self entriesOf: log).
	self assert: #fresh equals: (slots at: 1) payload
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testReadOnlyWholeRegionGrantForbidsGrowth [
	<conforms: 'F-34.3-100'>
	| region whole log flag |
	"§34.3 'whole-region and read-only grants correctly constraining growth'; §4.21.6 ('a
	read-only grant whose protected structural contract prohibits membership growth cannot coexist
	with that growth'); ADR-018 C.1 ('no read-only whole-region grant covers it at all'), B.3 step
	1 (a request incompatible with a live grant is BorrowConflict, never waited for). While a
	child holds a read-only borrow of the whole region, a fork asking for a lease into the region
	is refused before acceptance and runs nothing; once that grant has returned, the same request
	is accepted and the child grows the region."
	region := OwnedRegion create.
	whole := region control wholeRegionFootprint.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| reader before refusal |
		reader := scope
			fork: [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #read ]
			under: (BorrowRequest readOnly: whole).
		before := self admissionCounts.
		refusal := [
			scope
				fork: [ :authority | ConformanceAllocationCase logEntry: #grew in: log. #grew ]
				under: (AllocationRequest into: region named: #growth).
			#accepted ] on: BorrowConflict do: [ :e | e return: #BorrowConflict ].
		self assert: #BorrowConflict equals: refusal.
		self assert: before equals: self admissionCounts.
		flag at: 1 put: 1.
		scope join.
		self assert: #read equals: reader value ].
	TaskScope run: [ :scope |
		| grower |
		grower := scope
			fork: [ :authority |
				(authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #grown ].
				ConformanceAllocationCase logEntry: #grew in: log.
				#grew ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		self assert: #grew equals: grower value ].
	self assert: #(#grew) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testExclusiveWholeRegionGrantAdmitsGrowthOnlyForItsHolder [
	<conforms: 'F-34.3-100'>
	| region parent slots whole log flag |
	"§4.21.6 ('a compatible exclusive grant to the same child may cover existing storage while that
	child separately receives fresh-storage authority; a grant to another execution that would
	conflict with fresh allocation or access must be rejected'); ADR-018 C.1, B.3 step 1. One child
	receives an exclusive borrow of the whole region and a lease into it in one plan: accepted, it
	grows the owner's graph. While it holds them, a sibling's request for a lease into the region
	is BorrowConflict and runs nothing; after the join the owner reads the grown node."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	whole := region control wholeRegionFootprint.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| holder refusal |
		holder := scope
			fork: [ :authority |
				| node |
				node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #grown ].
				slots at: 1 put: node.
				[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ].
				#grown ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: whole }
				allocating: { AllocationRequest into: region named: #growth }).
		refusal := [
			scope
				fork: [ :authority | ConformanceAllocationCase logEntry: #intruded in: log. #intruded ]
				under: (AllocationRequest into: region named: #growth).
			#accepted ] on: BorrowConflict do: [ :e | e return: #BorrowConflict ].
		self assert: #BorrowConflict equals: refusal.
		flag at: 1 put: 1.
		scope join.
		self assert: #grown equals: holder value ].
	self assert: (self entriesOf: log) isEmpty.
	self assert: #grown equals: (slots at: 1) payload
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testOrdinaryFailureKeepsAnInstalledNode [
	<conforms: 'F-34.3-101'>
	| region parent slots footprint log baseLeases failure |
	"§34.3 'ordinary failure preserving already completed graph mutations'; §4.21.8 ('If a child
	allocates a node through an allocation lease, installs it into an authorized parent-owned
	slot, later fails or accepts cancellation, then the allocation and installed reference remain';
	'Fresh-storage authority returns before the structured operation delivers its outcome');
	ADR-018 C.3, D.3. The child installs a fresh node and then fails: the join delivers its
	failure, the node stays installed with the identity the child logged, and every lease has
	returned."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	baseLeases := self liveLeases.
	failure := TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| node |
				node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #inserted ].
				slots at: 1 put: node.
				ConformanceAllocationCase logEntry: node identityHash in: log.
				Error signal: 'the child fails after the insertion' ]
			under: (self slotPlanFor: footprint into: region).
		[ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ] ].
	self assert: failure notNil.
	self assert: 1 equals: failure failures size.
	self assert: #Error equals: failure failures first tag.
	self assert: #inserted equals: (slots at: 1) payload.
	self assert: (self entriesOf: log) first equals: (slots at: 1) identityHash.
	self assert: baseLeases equals: self liveLeases
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testCancellationKeepsAnInstalledNode [
	<conforms: 'F-34.3-101'>
	| region parent slots footprint log |
	"§4.21.8 (cancellation leaves the allocation and the installed reference as failure does), §8.9,
	§10.5; ADR-018 E.4. The child installs a fresh node and keeps polling; a sibling's failure
	cancels it. The join delivers the sibling's failure with the cancellation incorporated, the
	child's handle signals NoResult (cancelled), and the inserted node stays."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		| installer failure |
		installer := scope
			fork: [ :authority |
				| node |
				node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #inserted ].
				slots at: 1 put: node.
				ConformanceAllocationCase logEntry: #installed in: log.
				[ true ] whileTrue: [ Processor yield ].
				#neverReached ]
			under: (self slotPlanFor: footprint into: region).
		self waitUntil: [ (self entriesOf: log) includes: #installed ].
		scope fork: [ Error signal: 'a sibling fails, which cancels the installer' ].
		failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
		self assert: 1 equals: failure failures size.
		self assert: failure cancellation notNil.
		self assert: ([ installer value. false ] on: NoResult do: [ :e | e return: e isCancelled ]) ].
	self assert: #inserted equals: (slots at: 1) payload
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testACancelledChildKeepsItsLeaseThroughItsCleanup [
	<conforms: 'F-34.3-104'>
	| region parent slots footprint baseLeases script |
	"§34.3 'cancellation returning allocation authority only after settlement'; §4.21.3 ('After
	acceptance, cancellation follows structured settlement. It does not immediately return
	delegated authority'), §4.21.8, §4.21.9, §4.16.2; ADR-018 B.6, D.3. Order
	cancelledChildHoldsLeaseInCleanup: the holder installs a fresh node, returns its slot borrow and
	polls; a sibling, held until the installation (#holderInstalled), fails, which cancels the
	holder; the holder's ensure: block is held at #cleanupRuns. Meanwhile its allocation lease is
	still live (the ledger's lease count above the baseline) and the owner, reading the installed
	node from its own slot, faults on it (AccessSuspended, its authority suspended by the live
	lease; ADR-019 I.1). Released, the cleanup ends, the lease
	returns, and the join delivers the sibling's failure with the cancellation incorporated; then
	the owner reads the node and the lease count is back to the baseline."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	baseLeases := self liveLeases.
	script := ScheduleScript named: #cancelledChildHoldsLeaseInCleanup.
	script checkpoint: #holderInstalled for: 'holder104'.
	script checkpoint: #failerFails for: 'failer104'.
	script checkpoint: #cleanupRuns for: 'holder104'.
	script checkpoint: #ownerLooked.
	script order: #holderInstalled before: #failerFails.
	script order: #ownerLooked before: #cleanupRuns.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| holder seen failure |
			holder := scope
				fork: [ :authority |
					| node |
					Processor activeProcess name: 'holder104'.
					node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #fresh ].
					slots at: 1 put: node.
					authority leases first return.
					[ Checkpoint reach: #holderInstalled.
					  [ true ] whileTrue: [ Processor yield ] ]
						ensure: [ Checkpoint reach: #cleanupRuns ].
					#neverReached ]
				under: (self slotPlanFor: footprint into: region).
			scope fork: [
				Processor activeProcess name: 'failer104'.
				Checkpoint reach: #failerFails.
				Error signal: 'the sibling fails, which cancels the holder' ].
			self waitUntil: [ self isProcessNamed: 'holder104' waitingOn: #checkpoint ].
			seen := slots at: 1.
			self assert: self liveLeases > baseLeases.
			self assert: #AccessSuspended equals: (self class faultOf: [ seen payload ]).
			Checkpoint reach: #ownerLooked.
			failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
			self assert: 1 equals: failure failures size.
			self assert: failure cancellation notNil.
			self assert: ([ holder value. false ] on: NoResult do: [ :e | e return: e isCancelled ]).
			self assert: baseLeases equals: self liveLeases.
			self assert: #fresh equals: seen payload ] ]
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> closeOverPrivateStateUnder: growth log: aLog [
	"F-34.3-507's child: in a body of growth create a block over a mutable cell and an Array the child
	allocated before, and evaluate it there twice; the Array holds the count afterwards."
	| private var count |
	count := 0.
	private := Array new: 1.
	growth allocateDuring: [
		| block |
		block := [ count := count + 1. private at: 1 put: count. private ].
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [ block value. block value ])
			in: aLog ].
	ConformanceAllocationCase logEntry: count in: aLog.
	ConformanceAllocationCase logEntry: (private at: 1) in: aLog.
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> misunderstandUnder: growth log: aLog [
	"F-34.3-508's child: in a body of growth send a message that a node of the child's own storage does
	not understand, with another such node as its argument, and handle the exception there."
	| receiver argument |
	receiver := ConformanceGraphNode payload: #receiver.
	argument := ConformanceGraphNode payload: #argument.
	growth allocateDuring: [
		ConformanceAllocationCase
			logEntry: ([ receiver conformanceUnknown: argument ]
				on: MessageNotUnderstood, BoundaryViolation
				do: [ :e |
					e return: ((e isKindOf: MessageNotUnderstood) and: [
						e receiver == receiver and: [ e message arguments first == argument ] ]) ])
			in: aLog ].
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> buildAnExceptionUnder: growth log: aLog [
	"F-34.3-511's child: in a body of growth construct an exception, store a node of the child's own
	storage into it, signal and handle it there; then a store of the same node into an allocation of
	the lease shows whether growth's storage takes such a reference."
	| own |
	own := ConformanceGraphNode payload: #own.
	growth allocateDuring: [
		| failure built |
		failure := ConformanceAllocationFailure new.
		ConformanceAllocationCase
			logEntry: (ConformanceAllocationCase faultOf: [ failure setPayload: 1 reference: own ])
			in: aLog.
		ConformanceAllocationCase
			logEntry: ([ failure signal. #notHandled ]
				on: ConformanceAllocationFailure
				do: [ :e | e return: (e == failure and: [ e reference == own ]) ])
			in: aLog.
		built := ConformanceGraphNode payload: #built.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ built link: own ]) in: aLog ].
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> signalAnExceptionReturning: growth log: aLog [
	"F-34.3-512's child: construct an exception in a body of growth, signal it after the body with a
	handler that returns growth, and signal it again."
	| failure |
	failure := growth allocateDuring: [ ConformanceAllocationFailure new ].
	ConformanceAllocationCase
		logEntry: ([ failure signal. #notHandled ]
			on: ConformanceAllocationFailure
			do: [ :e | e return: (ConformanceAllocationCase faultOf: [ growth return ]) ])
		in: aLog.
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	ConformanceAllocationCase
		logEntry: ([ failure signal. #notHandled ]
			on: ConformanceAllocationFailure
			do: [ :e | e return: e == failure ])
		in: aLog.
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> storeAnExceptionUnder: growth log: aLog [
	"F-34.3-513's child: store an exception constructed in a body of growth into a node allocated
	there, and log what the node's link is then."
	growth allocateDuring: [
		| failure node |
		failure := ConformanceAllocationFailure new.
		node := ConformanceGraphNode payload: #built.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node link: failure ]) in: aLog.
		ConformanceAllocationCase logEntry: node link == failure in: aLog ].
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> failedChecksStoredInto: aNode log: aLog [
	"F-34.3-514's probe, run with a domain selected: provoke a failed check of a primitive (a store
	of a block into aNode, an object of that domain, which the runtime refuses) and one of Smalltalk
	code (error:), and log for each whether it was signalled and what storing the exception into
	aNode meets: refused, unless the exception lies in the domain. No Array holds the two: it would be
	allocated in the domain and refuse them itself."
	| byPrimitive byCode |
	byPrimitive := [ aNode link: [ 1 ]. nil ] on: BoundaryViolation do: [ :e | e return: e ].
	byCode := [ self error: 'a check of Smalltalk code fails'. nil ] on: Error do: [ :e | e return: e ].
	ConformanceAllocationCase logEntry: byPrimitive notNil in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ aNode link: byPrimitive ]) in: aLog.
	ConformanceAllocationCase logEntry: byCode notNil in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ aNode link: byCode ]) in: aLog
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> failChecksUnder: growth log: aLog [
	"F-34.3-514's child: failedChecksStoredInto:log: in a body of growth."
	growth allocateDuring: [
		self failedChecksStoredInto: (ConformanceGraphNode payload: #built) log: aLog ].
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> storeExecutableStateUnder: growth log: aLog [
	"F-34.3-509's child: try to store a block and its own activation into a node allocated under growth,
	inside the body and after it, the payload unchanged each time; then store a safe callable made from
	a block over an immutable binding, and evaluate it from the node."
	| node limit |
	limit := 3.
	node := growth allocateDuring: [ ConformanceGraphNode payload: #built ].
	growth allocateDuring: [
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: [ :x | x + limit ] ]) in: aLog.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: thisContext ]) in: aLog ].
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: [ :x | x + limit ] ]) in: aLog.
	ConformanceAllocationCase logEntry: node payload in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload: [ :x | x + limit ] asSafeCallable ]) in: aLog.
	ConformanceAllocationCase logEntry: (node payload value: 4) in: aLog.
	^ #done
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> linkDefaultAllocationUnder: growth log: aLog [
	"F-34.3-516's child: a node of the default lease's storage that holds a block of the child is stored
	into a node allocated under growth. Answers the latter."
	| default node |
	default := ConformanceGraphNode payload: [ :x | x + 1 ].
	node := growth allocateDuring: [ ConformanceGraphNode payload: #built ].
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node link: default ]) in: aLog.
	ConformanceAllocationCase logEntry: node link == default in: aLog.
	^ node
]

{ #category : #builders }
ConformanceAllocationLeaseTest class >> forkBuilderInOwnRegionBeneath: growth log: aLog [
	"F-34.3-517's parent, private in its allocations: with a region of its own selected it forks the
	grandchild, whose default lease therefore leads there, under a descendant lease of growth, which
	leads into the grandparent's region. The grandchild tries to store a reference to a default
	allocation into a node allocated under the descendant lease."
	| own |
	own := OwnedRegion create.
	own allocateDuring: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority |
					| default node |
					default := ConformanceGraphNode payload: #default.
					node := (authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #built ].
					ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node link: default ]) in: aLog.
					ConformanceAllocationCase logEntry: node link in: aLog.
					ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ default link: 1 ]) in: aLog.
					nil ]
				under: (AllocationRequest fromLease: growth named: #growth).
			scope join ] ].
	^ #done
]

{ #category : #fixtures }
ConformanceAllocationLeaseTest >> logsOf: aSelector private: aBoolean [
	"The entries a child logs that runs the class-side method aSelector (growth:log:) with a lease
	named #growth into a fresh region, with private allocation where aBoolean says so, else under a
	default lease in the test process's own region."
	| log request |
	log := self newLog.
	request := AllocationRequest into: OwnedRegion create named: #growth.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				ConformanceAllocationLeaseTest
					perform: aSelector
					with: (authority allocationNamed: #growth)
					with: log ]
			under: (aBoolean ifTrue: [ request , AllocationRequest private ] ifFalse: [ request ]).
		scope join ].
	^ self entriesOf: log
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testABlockOfTheBodyClosesOverPrivateState [
	<conforms: 'F-34.3-507'>
	"§34.3 'a block created in an allocateDuring: body of an explicit allocation lease capturing a
	mutable lexical cell and a reference to storage that the child owns privately, and being evaluated
	there, without a rejected store'; §4.21.4 ('Creating an execution-bound object is not a store into
	the storage of the lease'). For a child with private allocation and for one with a default lease."
	#(true false) do: [ :private |
		self
			assert: #(#ok 2 2) asArray
			equals: (self logsOf: #closeOverPrivateStateUnder:log: private: private) ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAMessageNotUnderstoodInTheBodyNamesAPrivateReceiver [
	<conforms: 'F-34.3-508'>
	"§34.3 'a message that a receiver owned privately by the child does not understand, sent in such a
	body: the exception that the runtime creates referring to the receiver, a handler of the child
	receiving it, and no store being rejected'; §4.21.4. The handler finds the receiver and the
	argument, both the child's own. For a child with private allocation and for one with a default
	lease."
	#(true false) do: [ :private |
		self
			assert: #(true) asArray
			equals: (self logsOf: #misunderstandUnder:log: private: private) ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnExceptionBuiltInTheBodyIsTheChildsOwn [
	<conforms: 'F-34.3-511'>
	"§34.3 'an exception that application code constructs in such a body not being an allocation of the
	lease: a store of a reference to storage that the child owns privately into one of its fields being
	accepted, the exception being signaled and handled inside the body, and the lease's footprint not
	containing it (§4.21.4)'. A node allocated beside it, which the lease's footprint does contain,
	refuses the same reference (BoundaryViolation)."
	self
		assert: #(#ok true #BoundaryViolation) asArray
		equals: (self logsOf: #buildAnExceptionUnder:log: private: true)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnExceptionBuiltInTheBodyOutlastsTheLease [
	<conforms: 'F-34.3-512'>
	"§34.3 'such an exception being signaled after the body has exited: its handler returning the
	lease, and a later signal on it by the child succeeding'; §4.21.9 ('Handling one does not keep the
	lease in use'). For a child with private allocation and for one with a default lease."
	#(true false) do: [ :private |
		self
			assert: #(#ok true true) asArray
			equals: (self logsOf: #signalAnExceptionReturning:log: private: private) ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnExceptionIsStoredAsAReferenceToTheWorkingDomain [
	<conforms: 'F-34.3-513'>
	"§34.3 'a store of such an exception into an allocation of the lease being validated as a reference
	to the child's working domain: admitted for a child whose default allocation lease has its
	destination in the same ownership domain, and rejected for a child with private allocation';
	§4.21.4, §4.21.7. The test process owns both destinations."
	self
		assert: #(#ok true) asArray
		equals: (self logsOf: #storeAnExceptionUnder:log: private: false).
	self
		assert: #(#BoundaryViolation false) asArray
		equals: (self logsOf: #storeAnExceptionUnder:log: private: true)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testFailedChecksReportFromOneDomain [
	<conforms: 'F-34.3-514'>
	| shared log |
	"§34.3 'a failed check that a primitive performs and a failed check that Smalltalk code performs
	being reported by exceptions in the same domain, under a selected shared region and under a selected
	explicit allocation lease'; §4.14.5, §4.21.4. Both exceptions lie in the working domain: neither may
	be stored into an object of the selected one, the shared region here, the lease of a child with
	private allocation there."
	shared := SharedRegion create.
	log := self newLog.
	shared allocateDuring: [
		ConformanceAllocationLeaseTest
			failedChecksStoredInto: (ConformanceGraphNode payload: #shared)
			log: log ].
	self assert: #(true #BoundaryViolation true #BoundaryViolation) asArray equals: (self entriesOf: log).
	self
		assert: #(true #BoundaryViolation true #BoundaryViolation) asArray
		equals: (self logsOf: #failChecksUnder:log: private: true)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testExecutableStateIsNotStoredUnderTheLease [
	<conforms: 'F-34.3-509'>
	"§34.3 'a store of an ordinary block and of a reified context into an allocation of an explicit
	lease being rejected before the receiving location changes, for a child with a default allocation
	lease in the same ownership domain and for a child with private allocation, and a safe callable
	constructed from a block whose captures are admissible for repeated sharing being stored'; §4.21.4,
	§6.9. BoundaryViolation in the body and after it, the slot unchanged. The test process owns both
	regions, so the default lease's destination and the explicit one's are of one ownership domain."
	#(false true) do: [ :private |
		self
			assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation #built #ok 7) asArray
			equals: (self logsOf: #storeExecutableStateUnder:log: private: private) ]
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testADefaultAllocationIsLinkedUnderTheLease [
	<conforms: 'F-34.3-516'>
	| region log node |
	"§34.3 'a reference to a default allocation being stored into an allocation of an explicit lease
	where both leases have destinations in one ownership domain, whatever the default allocation
	holds'; §4.21.5, §4.21.7. The default allocation holds a block of the child; the store of a
	reference to it is admitted, and the owner follows the reference after the join."
	region := OwnedRegion create.
	log := self newLog.
	node := TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [ :authority |
				ConformanceAllocationLeaseTest
					linkDefaultAllocationUnder: (authority allocationNamed: #growth)
					log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		child value ].
	self assert: #(#ok true) asArray equals: (self entriesOf: log).
	self assert: #built equals: node payload.
	self assert: 5 equals: (node link payload value: 4)
]

{ #category : #tests }
ConformanceAllocationLeaseTest >> testAnotherDomainsDefaultAllocationIsNotLinkedUnderTheLease [
	<conforms: 'F-34.3-517'>
	"§34.3 'a grandchild whose default allocation lease is in a region that its parent created and whose
	explicit descendant lease leads into the grandparent's domain: a store of a reference to a default
	allocation into an allocation of the explicit lease being rejected before the receiving location
	changes'; §4.21.7, §4.22.1. BoundaryViolation, the link still nil, and the grandchild goes on
	writing its default allocation."
	#(false true) do: [ :private |
		self
			assert: #(#BoundaryViolation nil #ok) asArray
			equals: (self logsOf: #forkBuilderInOwnRegionBeneath:log: private: private) ]
]
