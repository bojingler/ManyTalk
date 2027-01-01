"I am the owner-bound control capability of an OwnedRegion (spec §4.11.2, §4.12.1): allocation
authority and structural authority over the region, usable only by the recorded owning principal.
Copying a reference to me does not change my principal; a non-owner's operation fails with
OwnershipError before any effect; I never cross an independent boundary as ordinary shared data.
My storage is runtime-protected; every operation is an authority primitive with one acceptance
point.

I am also the management capability of a SharedRegion (§4.14.5 'Management'; ADR-019 J.1, J.6),
which SharedRegion >> control answers to its managing principal only — the creating process, or
its actor when a turn created it —; my every operation checks that principal again. There I
register subregions and ranges of the region's objects and lend them, or the whole region
(wholeRegionFootprint), through a structured operation's one under: plan; I grant no access of
my own, since the region's objects are open to every execution, and I hold no allocation
authority, which the SharedRegion itself carries for any holder. A registration or a grant over a
shared region is installed inside one quiescence round that flushes every process's authority
caches (J.6), so no process keeps accessing a lent object under a verdict cached before. A shared
region is never sealed and never becomes a transfer unit."
Class {
	#name : #RegionControl,
	#superclass : #IdentityObject,
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
RegionControl class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
RegionControl >> descriptor [
	<primitive: #regionControlDescriptor>
	self primitiveFailed
]

{ #category : #accessing }
RegionControl >> unit [
	"The TransferUnit that seals the region, or nil (§4.17.5). For the owner; OwnershipError for everybody else,
	a previous owner included. Answers while the region is lent too."
	<primitive: #regionUnit>
	^ OwnershipError signal: 'only the owner of a region may ask for its unit'
]

{ #category : #accessing }
RegionControl >> registeredFootprints [
	"The valid registered footprints of the controlled region (ranges and subregions), as a
	fresh Array in registration order (§4.13.1): an owner-only observation of the registration
	tree that grants nothing. Fails with OwnershipError for a non-owner."
	<primitive: #regionRegisteredFootprints>
	^ OwnershipError signal: 'only the owner may inspect the registrations of a region'
]

{ #category : #registering }
RegionControl >> registerSubregionContaining: members [
	"Atomically reassign the distinct members (an Array) to a fresh child subregion and answer
	its FootprintDescriptor. What my children have allocated in the region, by default or under an
	explicit allocation lease, is a member like my own allocations, and one Array may name objects of
	several children. So are the members of a subregion that has been unregistered. Fails with
	OwnershipError (not the owner), InvalidFootprint (a member of
	a subregion that is registered or of another region, or repeated), BorrowConflict (incompatible live grant, or a child
	that allocated a member still holds its lease: register after the join or the lease's return),
	RegionSealed, TransactionEffectError (§4.13.2). members is read once, as at: reads it:
	AccessSuspended while it is lent exclusively, OwnershipError where it is another process's."
	<primitive: #regionRegisterSubregion>
	^ InvalidFootprint signal: 'cannot register the subregion: it takes an Array of distinct members of the region that are in no registered subregion'
]

{ #category : #registering }
RegionControl >> registerRangeOf: indexedObject from: first length: count [
	"Atomically register a range of logical slots within indexedObject, recording the layout
	version it depends on; a zero-length range is permitted and overlaps nothing, not even a
	range around it (§4.13.4 'Empty footprints'). Fails with OwnershipError,
	InvalidFootprint (out of bounds, split access unit, not a member), BorrowConflict (a live
	borrow covers one of the slots — one beside them is no obstacle —, or a child that has
	allocated the object still runs, §4.21.5), RegionSealed,
	TransactionEffectError (§4.13.3)."
	<primitive: #regionRegisterRange>
	^ InvalidFootprint signal: 'cannot register the range from ', first printString, ' of length ', count printString, ': a range must lie within an Array of this region and overlap no registered one. An object of another kind is lent with the whole region (region control wholeRegionFootprint)'
]

{ #category : #registering }
RegionControl >> registerDisjointRanges: specifications [
	"Register all ranges or none, after bounds, layout and pairwise disjointness validation
	(§4.13.3); answer an Array of FootprintDescriptors in the order of specifications.
	specifications and each specification are read once, as at: reads them: AccessSuspended
	while one is lent exclusively, OwnershipError where it is another process's."
	<primitive: #regionRegisterDisjointRanges>
	^ InvalidFootprint signal: 'cannot register the ranges: each is { object. first. count } within a member of the region, and none overlaps another or a registered one'
]

{ #category : #registering }
RegionControl >> unregister: aFootprintDescriptor [
	"Invalidate a registration without changing ownership or contents (§4.13.5). The members of a
	subregion can be registered anew, together or apart, and a range registered within one of them stays
	registered. aFootprintDescriptor itself stays invalid for good. Fails with
	BorrowConflict when a live lease depends on it, TransactionEffectError in a transaction.
	A program that divides its data anew for each phase:

		parts do: [ :each | control unregister: each ].
		parts := pairs collect: [ :each | control registerSubregionContaining: each ]"
	<primitive: #regionUnregister>
	^ InvalidFootprint signal: 'cannot unregister ', aFootprintDescriptor printString
]

{ #category : #printing }
RegionControl >> printOn: aStream [
	aStream nextPutAll: 'a RegionControl'
]

{ #category : #borrowing }
RegionControl >> wholeRegionFootprint [
	"A fresh FootprintDescriptor of kind #region covering the whole region — every subdivision,
	registered or not (spec §4.13.4: a whole-region grant; ADR-018 B.3): what the owner lends
	read-only to let children read the region's data, or exclusively. While it is lent the region
	takes no allocation but the exclusive holder's: AccessSuspended (§4.12.2). Owner only
	(OwnershipError). It is no registration: registeredFootprints does not list it and
	unregister: refuses it (InvalidFootprint)."
	<primitive: #regionWholeFootprint>
	^ OwnershipError signal: 'only the owner of a region may lend it whole'
]
