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
- A child with private allocation that asks for its default lease gets OwnershipError (§4.21.4; half
  of F-34.3-550).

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
	self assert: #(1 4) equals: (self entriesOf: log).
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
	self assert: #(#OwnershipError true) equals: answers
]
