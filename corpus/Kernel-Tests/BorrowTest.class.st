"Borrowing (spec §4.11, §4.13.4, §4.15–4.16; ADR-018 B; WS-A6): what a program reaches of
grants and borrows. The footprints an owner lends — a whole region and the cells of a shared
storage — are descriptors that grant nothing and cross boundaries; they are no registrations.
The lease handles are made by acceptance only. The borrows themselves — owners suspended through
retained aliases, holders admitted, per-slot range checks, the structural refusals of C.8, the
shared-storage marks and the mandatory return — are exercised by mt-interp's executor tests over
this image until TaskScope fork:under: and the parallel collections accept plans with requests
(ADR-018 N, round 2), when Conformance-Borrowing takes them over."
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
BorrowTest >> testLeaseHandlesAreMadeByAcceptanceOnly [
	"ADR-018 B.2: a BorrowLease or an AllocationLease is the handle of an accepted plan's lease,
	never created directly."
	self should: [ BorrowLease new ] raise: Error.
	self should: [ AllocationLease new ] raise: Error
]
