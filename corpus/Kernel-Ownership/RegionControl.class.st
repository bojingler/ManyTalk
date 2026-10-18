"I am the owner-bound control capability of an OwnedRegion (spec §4.11.2, §4.12.1): allocation
authority and structural authority over the region, usable only by the recorded owning principal.
Copying a reference to me does not change my principal; a non-owner's operation fails with
OwnershipError before any effect; I never cross an independent boundary as ordinary shared data.
My storage is runtime-protected; every operation is an authority primitive with one acceptance
point."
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
	its FootprintDescriptor. Fails with OwnershipError (not the owner), InvalidFootprint (a
	member outside the leaf subdivision, or repeated), BorrowConflict (incompatible live
	grant), RegionSealed, TransactionEffectError (§4.13.2)."
	<primitive: #regionRegisterSubregion>
	^ InvalidFootprint signal: 'cannot register a subregion for ', members printString
]

{ #category : #registering }
RegionControl >> registerRangeOf: indexedObject from: first length: count [
	"Atomically register a range of logical slots within indexedObject, recording the layout
	version it depends on; a zero-length range is permitted. Fails with OwnershipError,
	InvalidFootprint (out of bounds, split access unit, not a member), RegionSealed,
	TransactionEffectError (§4.13.3)."
	<primitive: #regionRegisterRange>
	^ InvalidFootprint signal: 'cannot register the range ', first printString, '/', count printString
]

{ #category : #registering }
RegionControl >> registerDisjointRanges: specifications [
	"Register all ranges or none, after bounds, layout and pairwise disjointness validation
	(§4.13.3); answer an Array of FootprintDescriptors in the order of specifications."
	<primitive: #regionRegisterDisjointRanges>
	^ InvalidFootprint signal: 'cannot register the ranges ', specifications printString
]

{ #category : #registering }
RegionControl >> unregister: aFootprintDescriptor [
	"Invalidate a registration without changing ownership or contents (§4.13.5). Fails with
	BorrowConflict when a live lease depends on it, TransactionEffectError in a transaction."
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
	read-only to let children read the region's data, or exclusively. Owner only
	(OwnershipError). It is no registration: registeredFootprints does not list it and
	unregister: refuses it (InvalidFootprint)."
	<primitive: #regionWholeFootprint>
	^ OwnershipError signal: 'only the owner of a region may lend it whole'
]
