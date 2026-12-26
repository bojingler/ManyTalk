"The default allocation lease of a structured child (spec §4.3, §4.21.2, §4.21.5, §6.8.11; ADR-018
A9.1; the §34.3 'Delegated allocation' bullets the revision of 2026-10-19 added): every structured
child allocates, without an allocation plan, as fresh storage of the allocation domain its invoker
had selected when the child was accepted, excluded from everyone else until the child settles.

- F-34.3-203: a child's default allocations belong to the invoker's selected domain from
  allocation on — a node installs into the owner's borrowed slot, and its children Array is a
  member of the region the owner had selected around the fork —, keeping their identity.
- F-34.3-204 (interleaving ownerReadsInstalledDefaultNode): the owner reads the reference a child
  installed once the slot's borrow has returned, but faults on the node's contents until the child
  has settled — AccessSuspended, the owner's authority suspended by the live default lease
  (ADR-019 I.1) —; then it reads and writes the very node.
- F-34.3-207: the blocks a child creates are allocations of its default domain, kept in its
  storage and handed over with it; another process evaluating one gains no authority over the
  child's mutable cells (OwnershipError), while one over immutable bindings runs; the child's
  activations stay its own (Context >> tempAt:).
- Nor can the owner register a range of an object that such a child still works on and lend it to
  another child: BorrowConflict until the child has settled (§4.21.5; ADR-018 C.8).
- A child with private allocation that asks for its default lease gets OwnershipError (§4.21.4; half
  of F-34.3-550).
- F-34.3-532 to F-34.3-535 (§4.21.5, §11.4, §10.3, §4.23.5): what a child's surviving allocations
  may hold and what the invoker can do with it: a reference to storage the child owned privately,
  or a capability bound to the child, stays without authority for ever; storage another child still
  borrows is suspended only until that child settles; storage a child lends to its own descendant
  is no nearer to the invoker.
- F-34.3-531: a child stores a region it created into its default storage; its invoker gets the
  reference and no authority over the region.
- F-34.3-546 (§4.21.2): under a selected shared region, AllocationRequest private keeps what each
  callback allocates in its own region, and an object of the shared region refuses it.
- F-34.3-543 (§4.21.2): a collection and a fork are accepted without a plan while a shared region is
  selected. That their children then allocate in the region itself comes with direct shared
  allocation.

The children run class-side methods, so a child captures only the logs and the storage its plan
lends it. Written with slice A9 (ADR-018 amendment)."
Class {
	#name : #ConformanceDefaultAllocationTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #children }
ConformanceDefaultAllocationTest class >> installInto: slots log: aLog [
	"F-34.3-203's child: allocate a node with two children under the default allocation lease — no
	plan asks for it —, install it into the borrowed slot 1 of slots and answer it."
	| node |
	node := ConformanceGraphNode payload: #default children: 2.
	ConformanceAllocationCase logEntry: AllocationDomain defaultLease notNil in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ slots at: 1 put: node ]) in: aLog.
	ConformanceAllocationCase logEntry: node identityHash in: aLog.
	^ node
]

{ #category : #children }
ConformanceDefaultAllocationTest class >> blocksAndContextOf: aLog [
	"F-34.3-207's child: a block over a mutable cell, a block over an immutable binding and its own
	activation, kept in an Array of its default storage, which it answers after evaluating both
	blocks itself."
	| var count limit kept |
	count := 0.
	limit := 3.
	kept := Array new: 3.
	kept at: 1 put: [ count := count + 1 ].
	kept at: 2 put: [ :x | x + limit ].
	kept at: 3 put: thisContext.
	(kept at: 1) value.
	ConformanceAllocationCase logEntry: count in: aLog.
	ConformanceAllocationCase logEntry: ((kept at: 2) value: 1) in: aLog.
	^ kept
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testDefaultAllocationsBelongToTheSelectedDomain [
	<conforms: 'F-34.3-203'>
	| region parent slots footprint log node |
	"§34.3 'a structured child's default allocations belonging to the invoking execution's selected
	allocation domain from allocation onward'; §4.3 ('A structured child's default allocation lease
	is established together with the child's acceptance, in the allocation domain its invoking
	execution has selected at that moment'), §4.21.5, §4.21.11 (the default needs only the borrow);
	ADR-018 A9.1. The owner selects its region and forks a child under a slot borrow alone: the
	child has a default lease, its node installs, and after the join the owner holds the very node
	— the identity hash the child logged —, writes it under ordinary ownership and finds its
	children Array a member of the region."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	node := region allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ ConformanceDefaultAllocationTest installInto: slots log: log ]
				under: (BorrowRequest exclusive: footprint).
			scope join.
			child value ] ].
	self assert: { true. #ok. node identityHash } equals: (self entriesOf: log).
	self assert: node == (slots at: 1).
	node payload: #ownerWrites.
	self assert: #ownerWrites equals: node payload.
	self shouldnt: [ region registerRangeOf: node children from: 1 length: 2 ] raise: InvalidFootprint
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testTheInvokerReachesDefaultAllocationsOnlyAfterSettlement [
	<conforms: 'F-34.3-204'>
	| region parent slots footprint script |
	"§34.3 'the invoking execution reaching a child's surviving default allocations, as results or
	through installed references, only after the child's settlement'; §4.3 ('Only the child may
	access them until it settles'), §4.21.5, §4.21.7; ADR-018 A9.1, B.4 step 2. Order
	ownerReadsInstalledDefaultNode: the child installs a node of its default storage into the
	borrowed slot and returns the slot borrow explicitly (#leaseReturned, its first arrival
	there); the owner, held until then, reads the installed reference from its own slot and faults
	reading and writing the node (AccessSuspended: the owner's authority is present, the child's
	live default lease suspends it; ADR-019 I.1); released, the child settles, and the owner
	reads and writes the node — and the result handle answers it only after the join."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	script := ScheduleScript named: #ownerReadsInstalledDefaultNode.
	script checkpoint: #leaseReturned for: 'installer204' occurrence: 1.
	script checkpoint: #ownerLooks.
	script checkpoint: #ownerLooked.
	script checkpoint: #installerResumes for: 'installer204'.
	script order: #leaseReturned before: #ownerLooks.
	script order: #ownerLooks before: #ownerLooked.
	script order: #ownerLooked before: #installerResumes.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| installer seen |
			installer := scope
				fork: [ :authority |
					| node |
					Processor activeProcess name: 'installer204'.
					node := ConformanceGraphNode payload: #default.
					slots at: 1 put: node.
					authority leases first return.
					Checkpoint reach: #installerResumes.
					node ]
				under: (BorrowRequest exclusive: footprint).
			Checkpoint reach: #ownerLooks.
			seen := slots at: 1.
			self assert: (seen isKindOf: ConformanceGraphNode).
			self assert: #AccessSuspended equals: (self class faultOf: [ seen payload ]).
			self assert: #AccessSuspended equals: (self class faultOf: [ seen payload: #ownerWrites ]).
			Checkpoint reach: #ownerLooked.
			scope join.
			self assert: installer value == seen ] ].
	self assert: #default equals: (slots at: 1) payload.
	(slots at: 1) payload: #ownerWrites.
	self assert: #ownerWrites equals: (slots at: 1) payload
]

{ #category : #children }
ConformanceDefaultAllocationTest class >> keepWorkingOnAnArrayIn: slots authority: anAuthority explicit: aBoolean [
	"Allocate an Array, under the lease #growth or under the default one, install it into the borrowed
	slot 1 of slots and return the borrow: the owner has the reference while the lease lives. Once
	the owner has tried to lend it, answer what the Array holds."
	| mine |
	mine := aBoolean
		ifTrue: [ (anAuthority allocationNamed: #growth) allocateDuring: [ Array with: #mine ] ]
		ifFalse: [ Array with: #mine ].
	slots at: 1 put: mine.
	anAuthority leases first return.
	Checkpoint reach: ('installed' , aBoolean printString) asSymbol.
	Checkpoint await: ('ownerTried' , aBoolean printString) asSymbol.
	^ mine at: 1
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testARangeOfAChildsStorageIsNotLentWhileTheChildRuns [
	"§4.21.5 ('Until the grant returns: ... conflicting access through other aliases is excluded'),
	§4.13.4; ADR-018 C.8. A child installs an Array of its own into the owner's slot and runs on. The
	owner cannot register a range of it, alone, empty or in a batch, and so cannot lend the Array to
	another child: BorrowConflict, and nothing is registered. The child finds its Array as it left it.
	After the join the range is registered and lent. For a default allocation lease, which no grant tells
	of, and for an explicit one."
	#(false true) do: [ :explicit |
		| region own slots footprint built before plan answer range |
		region := OwnedRegion create.
		slots := region allocateDuring: [ Array new: 1 ].
		own := region allocateDuring: [ Array with: #own ].
		footprint := region registerRangeOf: slots from: 1 length: 1.
		plan := explicit
			ifTrue: [ (BorrowRequest exclusive: footprint) , (AllocationRequest into: region named: #growth) ]
			ifFalse: [ (BorrowRequest exclusive: footprint) asCapturePlan ].
		before := region registeredFootprints size.
		answer := region allocateDuring: [
			TaskScope run: [ :scope |
				| child |
				child := scope
					fork: [ :authority |
						ConformanceDefaultAllocationTest
							keepWorkingOnAnArrayIn: slots
							authority: authority
							explicit: explicit ]
					under: plan.
				Checkpoint await: ('installed' , explicit printString) asSymbol.
				AllocationDomain select: nil during: [
					| installed |
					installed := slots at: 1.
					{ [ region registerRangeOf: installed from: 1 length: 1 ].
					  [ region registerRangeOf: installed from: 1 length: 0 ].
					  [ region registerDisjointRanges: { { own. 1. 1 }. { installed. 1. 1 } } ] } do: [ :each |
						self assert: #BorrowConflict equals: (self class faultOf: each) ].
					self assert: before equals: region registeredFootprints size ].
				Checkpoint reach: ('ownerTried' , explicit printString) asSymbol.
				scope join.
				child value ] ].
		self assert: #mine equals: answer.
		built := slots at: 1.
		range := region registerRangeOf: built from: 1 length: 1.
		TaskScope run: [ :scope |
			scope fork: [ built at: 1 put: #second ] under: (BorrowRequest exclusive: range).
			scope join ].
		self assert: #second equals: (built at: 1) ]
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testABlockOfAChildGrantsNoAuthorityOverItsCells [
	<conforms: 'F-34.3-207'>
	| log kept |
	"§34.3 'a block created under a default allocation lease giving another process no authority
	over its mutable cells'; §4.21.5 ('delegated allocation includes the ordinary blocks ... the
	runtime creates for the child's execution'), §6.8.1, §6.8.11 ('Evaluated there, a block whose
	environment includes a mutable lexical cell signals OwnershipError before its body begins; a
	block whose captures are immutable bindings runs with the evaluating process's own
	authority'); ADR-018 A9.1. The child keeps two blocks and its activation in an Array of its
	default storage and answers it: the owner receives it after the join, evaluating the block
	over the child's mutable cell fails before its body runs (the child's count unchanged), the
	block over an immutable binding runs, and reading a temporary of the child's activation
	is OwnershipError."
	log := self newLog.
	kept := TaskScope run: [ :scope |
		| child |
		child := scope fork: [ ConformanceDefaultAllocationTest blocksAndContextOf: log ].
		scope join.
		child value ].
	self assert: #(1 4) asArray equals: (self entriesOf: log).
	self assert: #OwnershipError equals: (self class faultOf: [ (kept at: 1) value ]).
	self assert: 11 equals: ((kept at: 2) value: 8).
	self assert: #OwnershipError equals: (self class faultOf: [ (kept at: 3) tempAt: 1 ])
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testAPrivateChildHasNoDefaultLease [
	| answers |
	"§4.21.4 ('A child with private allocation or direct shared allocation holds no default allocation
	lease. For such a child the request fails with OwnershipError'), for private allocation: a child
	under AllocationRequest private is refused, one under no plan gets its lease, a default one. The
	other half of F-34.3-550 waits for direct shared allocation, which is not built: a child forked
	while a shared region is selected holds a default lease."
	answers := TaskScope run: [ :scope |
		| private leased |
		private := scope
			fork: [ ConformanceAllocationCase faultOf: [ AllocationDomain defaultLease ] ]
			under: AllocationRequest private.
		leased := scope fork: [ AllocationDomain defaultLease isDefault ].
		scope join.
		{ private value. leased value } ].
	self assert: #(#OwnershipError true) asArray equals: answers
]

{ #category : #children }
ConformanceDefaultAllocationTest class >> privateObject [
	"An Array in a region the active process creates, which it owns privately (Companion §1.2)."
	^ OwnedRegion create allocateDuring: [ Array with: #private ]
]

{ #category : #children }
ConformanceDefaultAllocationTest class >> ownHandlesWith: anAuthority [
	"The child of F-34.3-534 and F-34.3-531: its lease, its default lease and a region it creates,
	each stored into an Array of its default storage, which it answers. The region is its own until it
	ends: the child allocates there."
	| kept region |
	kept := Array new: 4.
	region := OwnedRegion create.
	kept at: 1 put: (anAuthority allocationNamed: #growth).
	kept at: 2 put: AllocationDomain defaultLease.
	kept at: 3 put: region.
	kept at: 4 put: (region allocateDuring: [ Array new: 1 ]) size.
	^ kept
]

{ #category : #children }
ConformanceDefaultAllocationTest class >> lendFreshStorageInto: slots under: anAuthority log: aLog [
	"F-34.3-535's child: install an Array of its default storage into the borrowed slot 1 of slots,
	return that borrow, and lend the Array's first two slots to a descendant."
	| buffer range |
	buffer := Array new: 3.
	slots at: 1 put: buffer.
	anAuthority leases first return.
	range := (AllocationDomain defaultLease temporaryDisjointRangesOf: buffer specifications: #(#(1 2))) first.
	TaskScope run: [ :scope |
		scope
			fork: [
				Processor activeProcess name: 'descendant535'.
				buffer at: 1 put: #descendant.
				Checkpoint reach: #descendantHolds.
				Checkpoint reach: #descendantEnds ]
			under: (BorrowRequest exclusive: range).
		scope join ].
	ConformanceAllocationCase logEntry: (buffer at: 1) in: aLog.
	Checkpoint reach: #descendantGone.
	Checkpoint reach: #lenderEnds
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testAPrivateResultFailsButInsideAnArrayStaysOutOfReach [
	<conforms: 'F-34.3-532'>
	| failure results inner |
	"§34.3 'a parallelCollect: callback returning an object of a region that it created: the callback
	failing with a boundary failure and the operation signaling collection failure; and the same
	object returned inside an array of the callback's default allocation lease: the operation
	completing, identity operations on the reference succeeding, and every protected access failing
	with an OwnershipError that is not an AccessSuspended, also after a retry' (§11.4 'Result
	validation examines the reference that a callback returns, not the graph behind it', §4.21.5;
	Companion §1.2)."
	failure := [ #(1) parallelCollect: [ :i | ConformanceDefaultAllocationTest privateObject ] ]
		on: CollectionFailure
		do: [ :f | f return: f ].
	self assert: #(1) asArray equals: failure positions.
	self assert: #BoundaryViolation equals: failure failures first className.
	results := #(1 2) parallelCollect: [ :i | Array with: ConformanceDefaultAllocationTest privateObject ].
	inner := results first first.
	self assert: inner == results first first.
	self deny: inner == results last first.
	self assert: inner class == Array.
	self assert: inner identityHash equals: results first first identityHash.
	{ [ inner at: 1 ]. [ inner at: 1 put: #invoker ]. [ inner first ] } do: [ :access | | attempts |
		attempts := OrderedCollection new.
		[ access value ] on: OwnershipError do: [ :e |
			attempts add: e class name asSymbol.
			attempts size < 3 ifTrue: [ e retry ] ifFalse: [ e return: nil ] ].
		self assert: #(#OwnershipError #OwnershipError #OwnershipError) asArray equals: attempts asArray ]
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testAResultAnotherChildStillBorrowsIsSuspended [
	<conforms: 'F-34.3-533'>
	| region data holder dataRange holderRange holding flag |
	"§34.3 'a task scope in which one child returns a reference to storage of the owner that another
	child still holds under an exclusive borrow: the owner's access through the observed result
	signaling AccessSuspended, a handler of OwnershipError receiving it, and the same access
	succeeding once the borrowing child has settled' (§10.3, §4.15.6, §33.6). The first child reads
	the reference in the slot it borrows; the second holds the Array it refers to."
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: #owner ].
	holder := region allocateDuring: [ Array with: data ].
	dataRange := region registerRangeOf: data from: 1 length: 1.
	holderRange := region registerRangeOf: holder from: 1 length: 1.
	holding := self newFlag.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| reader borrower seen received |
		borrower := scope
			fork: [
				data at: 1 put: #borrower.
				holding at: 1 put: 1.
				[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ] ]
			under: (BorrowRequest exclusive: dataRange).
		reader := scope fork: [ holder at: 1 ] under: (BorrowRequest readOnly: holderRange).
		seen := reader value.
		self waitUntil: [ (holding at: 1) = 1 ].
		self assert: seen == data.
		received := [ seen at: 1 ] on: OwnershipError do: [ :e | e return: e class name asSymbol ].
		self assert: #AccessSuspended equals: received.
		self assert: #AccessSuspended equals: (self class faultOf: [ seen at: 1 put: #owner ]).
		flag at: 1 put: 1.
		borrower outcome.
		self assert: #borrower equals: (seen at: 1).
		seen at: 1 put: #owner.
		scope join ].
	self assert: #owner equals: data first
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testACapabilityOfASettledChildGrantsItsInvokerNothing [
	<conforms: 'F-34.3-534'>
	<conforms: 'F-34.3-531'>
	| region kept own |
	"§34.3 'a lease or owner-bound capability of a settled child found in its surviving allocations
	being unusable by the invoking execution' (§4.21.5: 'capabilities bound to it are unusable,
	through such references as through any other'; §7.5): the child answers an Array of its default
	storage with its explicit lease, its default lease and a region it created. The invoker reads the
	Array, and selecting any of the three is OwnershipError; the destination region is the invoker's
	as before.

	And §34.3 'a child storing a reference to a region it created into an object of its default
	allocation lease and returning that object: the store succeeding, and the invoking execution's
	access through the reference failing with OwnershipError after settlement': allocating into the
	region, registering a subregion of it and defining a unit over it are each refused, with an
	OwnershipError that is no AccessSuspended."
	region := OwnedRegion create.
	kept := TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [ :authority | ConformanceDefaultAllocationTest ownHandlesWith: authority ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		child value ].
	self assert: 4 equals: kept size.
	self assert: 1 equals: (kept at: 4).
	#(1 2 3) do: [ :i |
		self assert: #OwnershipError equals: (self class faultOf: [ (kept at: i) allocateDuring: [ Array new: 1 ] ]) ].
	own := kept at: 3.
	self assert: (own isKindOf: OwnedRegion).
	self assert: #OwnershipError equals: (self class faultOf: [ own registerSubregionContaining: (Array with: kept) ]).
	self assert: #OwnershipError equals: (self class faultOf: [ TransferUnit define: own ]).
	self assert: #ok equals: (self class faultOf: [ region allocateDuring: [ Array new: 1 ] ])
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testStorageLentToADescendantStaysExcludedFromTheInvoker [
	<conforms: 'F-34.3-535'>
	| region slots footprint log script |
	"§34.3 'a child lending part of the fresh storage of its default allocation lease to its own
	structured descendant before it settles, with the invoking execution still excluded' (§4.23.2,
	§4.23.5, §4.21.5), order invokerLooksAtStorageLentOn: the invoker reads the reference the child
	installed in the slot whose borrow it has returned. While the descendant holds the first two
	slots of the Array, the invoker is excluded from them and from the third, which the child kept;
	it still is when the descendant has settled and the child reads what that wrote; it reads all
	of it once the child has settled."
	region := OwnedRegion create.
	slots := region allocateDuring: [ Array new: 1 ].
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	script := ScheduleScript named: #invokerLooksAtStorageLentOn.
	script checkpoint: #descendantHolds for: 'descendant535'.
	script checkpoint: #invokerLooks.
	script checkpoint: #invokerLooked.
	script checkpoint: #descendantEnds for: 'descendant535'.
	script checkpoint: #descendantGone for: 'lender535'.
	script checkpoint: #invokerLooksAgain.
	script checkpoint: #invokerLookedAgain.
	script checkpoint: #lenderEnds for: 'lender535'.
	script order: #descendantHolds before: #invokerLooks.
	script order: #invokerLooks before: #invokerLooked.
	script order: #invokerLooked before: #descendantEnds.
	script order: #descendantGone before: #invokerLooksAgain.
	script order: #invokerLooksAgain before: #invokerLookedAgain.
	script order: #invokerLookedAgain before: #lenderEnds.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| seen |
			scope
				fork: [ :authority |
					Processor activeProcess name: 'lender535'.
					ConformanceDefaultAllocationTest lendFreshStorageInto: slots under: authority log: log ]
				under: (BorrowRequest exclusive: footprint).
			Checkpoint reach: #invokerLooks.
			seen := slots at: 1.
			self assert: #AccessSuspended equals: (self class faultOf: [ seen at: 1 ]).
			self assert: #AccessSuspended equals: (self class faultOf: [ seen at: 3 put: #invoker ]).
			Checkpoint reach: #invokerLooked.
			Checkpoint reach: #invokerLooksAgain.
			self assert: #AccessSuspended equals: (self class faultOf: [ seen at: 1 ]).
			self assert: #AccessSuspended equals: (self class faultOf: [ seen at: 3 put: #invoker ]).
			Checkpoint reach: #invokerLookedAgain.
			scope join.
			self assert: #descendant equals: (seen at: 1).
			seen at: 3 put: #invoker.
			self assert: #(#descendant nil #invoker) asArray equals: seen asArray ] ].
	self assert: #(#descendant) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testStructuredOperationsNeedNoPlanUnderASharedRegion [
	<conforms: 'F-34.3-543'>
	| shared log doubled answered |
	"§34.3 'a parallel collection and a task-scope fork invoked while a shared region is selected
	being accepted without an allocation plan' (§4.21.2: 'a structured operation invoked under such a
	selection does not fail for that reason'): both run their children and answer, a reduction and
	an empty collection too, and the children allocate."
	shared := SharedRegion create.
	log := self newLog.
	doubled := shared allocateDuring: [ #(1 2 3) parallelCollect: [ :i | (Array with: i * 2) first ] ].
	self assert: #(2 4 6) asArray equals: doubled asArray.
	answered := shared allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [ ConformanceAllocationCase logEntry: #ran in: log. (Array with: #answer) first ].
			scope join.
			child value ] ].
	self assert: #answer equals: answered.
	self assert: #(#ran) asArray equals: (self entriesOf: log).
	self assert: 6 equals: (shared allocateDuring: [ #(1 2 3) parallelReduceFixed: [ :a :b | a + b ] initial: 0 ]).
	self assert: (shared allocateDuring: [ #() parallelCollect: [ :i | i ] ]) isEmpty
]

{ #category : #children }
ConformanceDefaultAllocationTest class >> privateIn: shared at: anInteger log: aLog [
	"F-34.3-546's callback: it allocates an Array without a selection, stores it into the shared
	region's object shared and into another allocation of its own, writes it, and asks for its default
	lease; the log gets the four outcomes. An Array that it allocates in the shared region is stored
	there."
	| own holder region |
	own := Array with: anInteger.
	holder := Array new: 1.
	region := shared at: 4.
	aLog at: anInteger put: {
		(self faultOf: [ shared at: anInteger put: own ]).
		(self faultOf: [ holder at: 1 put: own ]).
		(self faultOf: [ own at: 1 put: anInteger * 10 ]).
		(self faultOf: [ AllocationDomain defaultLease ]) } printString asSymbol.
	shared at: anInteger put: (region allocateDuring: [ Array with: own first ]).
	^ own first
]

{ #category : #tests }
ConformanceDefaultAllocationTest >> testPrivateAllocationUnderASharedRegionStaysPrivate [
	<conforms: 'F-34.3-546'>
	| region shared log answers failure |
	"§34.3 'the same collection' — invoked while a shared region is selected — 'under
	AllocationRequest private keeping each callback's allocations in its own process-owned region, a
	store of one into an object of the shared region failing with BoundaryViolation' (§4.21.2: 'its
	mutable allocations can be neither stored into objects of the shared region nor returned as
	ordinary results', §4.14.5, §11.4). A callback writes and links its allocations as their owner,
	holds no default lease, and has what it allocates in the shared region stored there; a result
	that it allocated privately fails it."
	region := SharedRegion create.
	shared := region allocateDuring: [ Array new: 4 ].
	shared at: 4 put: region.
	log := SharedStorage size: 3 initial: nil.
	answers := region allocateDuring: [
		#(1 2 3)
			parallelCollect: [ :i | ConformanceDefaultAllocationTest privateIn: shared at: i log: log ]
			under: AllocationRequest private ].
	self assert: #(10 20 30) asArray equals: answers asArray.
	1 to: 3 do: [ :i |
		self assert: #'#(#BoundaryViolation #ok #ok #OwnershipError)' equals: (log at: i).
		self assert: i * 10 equals: ((shared at: i) at: 1) ].
	failure := [ region allocateDuring: [ #(1) parallelCollect: [ :i | Array with: i ] under: AllocationRequest private ] ]
		on: CollectionFailure
		do: [ :f | f return: f ].
	self assert: #BoundaryViolation equals: failure failures first className
]
