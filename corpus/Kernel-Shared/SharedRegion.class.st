"I am a shared region of ordinary objects (spec §4.5, §4.14.5; ADR-019 J): a region of the shared
domain whose objects any process holding a reference to them may read and write, slot by slot,
each access one linearizable event (§3.3), through the objects' own methods (§4.14.5). I am the
boundary-shareable capability to allocate into the region: any holder may select me for
allocation, and what it allocates then belongs to the region from allocation on (§4.12.2; no
existing object is ever converted, §4.5).

	| shared counter |
	shared := SharedRegion create.
	counter := shared allocateDuring: [ Counter new ].
	shared control registerSubregionContaining: { counter }.

Every store into one of my objects is validated for repeated sharing before the slot changes
(BoundaryViolation for a process-owned object, F-34.3-225); a compound update is atomic only
inside Transaction atomic:, whose commit publishes it as one event (F-34.3-227). The region's
management capability, a RegionControl, is owner-bound: control answers it to the managing
principal only — the creating process, or its actor (OwnershipError otherwise) —, which
registers subregions and ranges and lends them, or the whole region, through a structured
operation's one under: plan (F-34.3-226). My objects never become a transfer unit or owned
storage. Creation is refused inside a transaction; allocating into me inside one is tentative.
An image keeps no shared region but the boot one (region 0). control is a corpus choice; my
layout is mt_core::layout::shared_region (runtime-protected slots).

Slice M5.0 declares me (well-known class 75, a protocol object of the boundary engine); the
primitives fail into their method bodies until WS-A9.4 builds shared regions (ADR-019 J)."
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
	"A fresh shared region managed by the invoking process (or its actor), answered as its
	boundary-shareable capability (ADR-019 J.1). TransactionEffectError inside a transaction;
	ResourceExhausted when no region can be established."
	<primitive: #sharedRegionCreate>
	^ self error: 'SharedRegion create is not available yet (primitive #sharedRegionCreate, ADR-019 J.1; WS-A9.4)'
]

{ #category : #accessing }
SharedRegion >> control [
	"The region's owner-bound RegionControl, for the managing principal only (ADR-019 J.1, J.6;
	OwnershipError otherwise)."
	<primitive: #sharedRegionControl>
	^ self error: 'SharedRegion >> control is not available yet (primitive #sharedRegionControl, ADR-019 J.1; WS-A9.4)'
]

{ #category : #allocating }
SharedRegion >> allocateDuring: aBlock [
	"Evaluate aBlock with the receiver as the current process's allocation domain: every object
	the execution allocates in it belongs to the region from allocation on (§4.12.2; ADR-019
	J.2); the previous domain is restored on every exit."
	^ AllocationDomain select: self during: aBlock
]
