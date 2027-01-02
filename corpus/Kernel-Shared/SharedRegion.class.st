"I am a shared region of ordinary objects (spec §4.5, §4.14.5; ADR-019 J): a region of the shared
domain, created empty, whose objects any process holding a reference to one may read and write,
slot by slot, through the objects' own methods (§4.14.5 'Access'). I am the boundary-shareable
capability to allocate into the region: whoever holds me may select me for allocation, and what
the selecting execution allocates then belongs to the region from allocation on, a constructor's
objects included (§4.12.2). No existing object is ever converted (§4.5): an object allocated
elsewhere stays where it was.

	| shared counter |
	shared := SharedRegion create.
	counter := shared allocateDuring: [ Counter new ].
	shared control registerSubregionContaining: { counter }.

Who may do what:
- allocate: any holder of me, through allocateDuring: (AllocationDomain select:during:), and the
  children of a structured operation started while I am selected, without being given me (§4.21.2):
  a fork of a TaskScope, the callbacks of parallelCollect: and its kin. What they make is mine from
  then on, and holds nothing that is theirs alone; AllocationRequest private gives them a place of
  their own. Blocks, exceptions and a value's construction storage are allocated in the process's own
  region all the same — a signalled exception records its Context, which no shared object may hold,
  and a completed value leaves the region anyway (§4.14.5 'Sharing'). While
  I am lent as a whole an allocation is refused with AccessSuspended before it is made, or waits
  (below), whoever makes it, but for the holder of an exclusive borrow (§4.12.2).
- read and write: every execution holding a reference to one of my objects, each read and each
  write of a slot one shared access (§3.3): linearizable outside a transaction, part of the
  transaction's coherent view inside one (§16.3). A store is validated for repeated sharing
  before the slot changes: a process-owned or actor-owned object, an ordinary block or a Context
  is BoundaryViolation (F-34.3-225); values, SharedReferences, actor references and objects of
  shared regions are stored. There is no read-only attenuation of an individual object; a
  compound update over several slots is atomic only inside Transaction atomic:, whose commit
  publishes it as one event that ordinary readers never observe in part (F-34.3-227).
- manage: my managing principal only — the process that created me, or its actor when a turn
  did. control answers my RegionControl to it alone (OwnershipError for anyone else): it
  registers subregions and ranges of my objects (registerSubregionContaining:,
  registerRangeOf:from:length:) and lends them, or the whole region (control
  wholeRegionFootprint), through a structured operation's one under: plan (F-34.3-226). While a
  borrow lives the lent objects are decided per access: an exclusive borrow admits its holder
  and suspends every other execution's access, a read-only one admits every read and suspends
  every write, the borrower's own included — AccessSuspended, an OwnershipError. A borrower's
  writes stay ordinary shared writes. grants lists the ordinary grants I lend, for my manager.
- wait: SharedRegion awaitAccessDuring: has the accesses that a borrow suspends wait for its return
  instead, for everything the process does meanwhile (§4.14.5 'Waiting accesses'), and an allocation into
  me that a borrow of the whole region excludes as well.

My objects never become a transfer unit or owned storage (TransferUnit define: refuses me), and
an image keeps no shared region but the boot one, region 0: saving an image while one of me lives
is refused. Transactions: creating me is refused inside Transaction atomic:
(TransactionEffectError); allocating into me inside one is tentative — the attempt's objects are
its own until it commits, and an abort takes them away —; lending me inside one goes through a
transaction-compatible collection's plan, whose grants are transaction-local and have all returned
when the operation answers (ADR-020 H.2, I.6; since WS-A10.2). I am runtime-protected
(mt_core::layout::shared_region: the region, its descriptor, the manager's pid and the control),
a protocol object every boundary admits; control and grants are corpus choices.

Copying (slice WS-K72, D178): copy is refused (shouldNotImplement) — I am the capability to
allocate into one region, and no object is ever converted, so a region of copies is what
allocateDuring: a new region builds —, and deepCopy answers me (D174 (3)). copy of one of my
objects is consistent: it is made inside Transaction atomic: (IdentityObject >> copy)."
Class {
	#name : #SharedRegion,
	#superclass : #IdentityObject,
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedRegion class >> new [
	"Shared regions are created by create, never directly."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
SharedRegion class >> create [
	"A fresh, empty shared region managed by the invoking process (or its actor), answered as its
	boundary-shareable capability (ADR-019 J.1). TransactionEffectError inside a transaction;
	ResourceExhausted when no region can be established."
	<primitive: #sharedRegionCreate>
	^ ResourceExhausted signal: 'cannot create a shared region'
]

{ #category : #waiting }
SharedRegion class >> awaitAccessDuring: aBlock [
	"The value of aBlock. While it runs, an access to an object of a shared region that a borrow suspends waits until the
	borrow is returned, where it would signal AccessSuspended otherwise (§4.14.5): each read and each write of a slot, in
	whatever method, by reflection or a primitive as well.

		SharedRegion awaitAccessDuring: [ counter increment ]

	The wait can be cancelled, and then the slot hasn't been touched. It can last forever, and it makes nothing atomic: a
	method that touches two slots may wait before each. Accesses to one slot go on in the order in which they began to
	wait. AccessSuspended all the same where the process itself or one of its structured ancestors holds the borrow, which
	can't be returned before the access has ended. at: and at:put: on a SharedStorage don't wait: awaitAt: and
	awaitAt:put: do.

	An allocation into a shared region that is lent as a whole waits too, in no order: by new, in a constructor, or by
	shallowCopy. That one waits for its receiver, reads it, and then waits for its region if that is lent meanwhile. It reads
	nothing again.

	The description of a failure doesn't wait: what is lent as it is made is unreadable in it (§19.11.5). What it has to tell is best
	read before the failure is signalled. A handler that reads what is lent waits.

	The selection belongs to the process and to the time: a structured child forked meanwhile begins with it, a future
	doesn't, and a block made meanwhile and run later isn't covered. Inside a transaction the attempt begins again once
	the borrow is returned."
	| previous |
	previous := self privateAwaitAccess: nil.
	^ [ self privateAwaitAccess: true. aBlock ensure: [ ] ] ensure: [ self privateAwaitAccess: previous ]
]

{ #category : #private }
SharedRegion class >> privateAwaitAccess: aBooleanOrNil [
	"Whether the running process waits for borrows over the objects of shared regions. aBooleanOrNil is what it does from now
	on, or nil to leave it. Answers what it did before."
	<primitive: #sharedRegionAwaitAccess>
	^ self primitiveFailed
]

{ #category : #accessing }
SharedRegion >> control [
	"The region's owner-bound RegionControl, for the managing principal only (ADR-019 J.1, J.6;
	OwnershipError otherwise)."
	<primitive: #sharedRegionControl>
	^ OwnershipError signal: 'only the managing principal of a shared region holds its control'
]

{ #category : #accessing }
SharedRegion >> descriptor [
	"The region's read-only RegionDescriptor, through the control: for the managing principal
	only (OwnershipError otherwise)."
	^ self control descriptor
]

{ #category : #testing }
SharedRegion >> isSealed [
	"A shared region is never sealed: it never becomes a transfer unit (§4.14.5)."
	^ false
]

{ #category : #allocating }
SharedRegion >> allocateDuring: aBlock [
	"Evaluate aBlock with the receiver as the current process's allocation domain: every object
	the execution allocates in it belongs to the region from allocation on (§4.12.2; ADR-019
	J.2); the previous domain is restored on every exit."
	^ AllocationDomain select: self during: aBlock
]

{ #category : #registering }
SharedRegion >> registerSubregionContaining: members [
	"Move the listed objects of the region's root subdivision into a fresh registered subregion
	and answer its FootprintDescriptor (§4.13.2), for the managing principal only."
	^ self control registerSubregionContaining: members
]

{ #category : #registering }
SharedRegion >> registeredFootprints [
	"The valid registered footprints of the region, in registration order (§4.13.1): an
	observation for the managing principal only, which grants nothing."
	^ self control registeredFootprints
]

{ #category : #inspecting }
SharedRegion >> grants [
	"The ordinary grants the manager currently lends from the region, as read-only records {
	mode. footprintKind. holderPid. state } — the records OwnedRegion >> grants answers (ADR-018
	K; ADR-019 J.9) —, for the managing principal only (OwnershipError). An ordinary inspection
	(spec §4.16.7)."
	<primitive: #regionGrants>
	^ OwnershipError signal: 'only the managing principal of a shared region inspects its grants'
]

{ #category : #printing }
SharedRegion >> printOn: aStream [
	aStream nextPutAll: 'a SharedRegion'
]

{ #category : #copying }
SharedRegion >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — I am the capability to allocate
	into one region and no object is ever converted (§4.5): a region of copies is what
	allocateDuring: a new region builds."
	^ self shouldNotImplement
]

{ #category : #copying }
SharedRegion >> deepCopyInto: copies [
	"A protocol object: my own deep copy (D174 (3)), where copy is refused."
	^ self
]

{ #category : #copying }
SharedRegion >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
