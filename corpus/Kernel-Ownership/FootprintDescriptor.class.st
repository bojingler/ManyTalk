"I identify registered storage (spec §4.13.1): a whole registered subregion (#subregion), a
registered range of logical slots within one indexed object (#range), or a finite union of
nonoverlapping footprints of one region or one shared storage (#union) — and, for lending
(ADR-018 B.3, B.5), a whole region
(#region, RegionControl >> wholeRegionFootprint) or every cell of a shared storage
(#sharedStorage, SharedStorageControl >> footprint). A range of a shared storage's slots (#range,
SharedStorageControl >> registerRangeFrom:length:, §4.14.1) has neither a region nor a target: I do not
show which storage it is.

I grant nothing (§4.11.2). So as long as I describe what is registered, I cross every boundary, whatever my
kind, a subregion, a range and a union included: a block may capture me, a future may answer me, a failure's
summary keeps me (§19.12.3), and everywhere I am the same object. A borrower lends on the union that was
lent to it as it is. Only a temporary footprint (below) crosses no boundary.

Everybody can ask me for my kind, my first slot, my length and isValid, and a union for its parts. What I
cover, the target of a range or a storage and the parts of a subregion, I tell the owner or manager and
whoever has a live loan of it, and nobody else (OwnershipError). To let others read, pass them a reference,
not me: control readOnly for a storage.
I hold what I cover as long as I am registered. When that has ended, or my owner has, target is nil, and
whoever has kept me keeps nothing alive by it. (The footprints of a shared storage end with its manager.)

I denote storage, not a transitive object graph. An empty range, or a subregion without a member,
denotes no location: it overlaps nothing and may be lent beside whatever surrounds it, but not twice
in one mutable partition (§4.13.4, §4.16.3). A structural mutation that cannot preserve a
registration invalidates its descriptor atomically; using an invalid descriptor fails with
InvalidFootprint (§4.13.4), and isValid reports the current state. I am an immutable-content
identity object created by the runtime (or, for a union, by unionOf:); parts answers a fresh Array
each time, and storing into it changes nothing in me. A BorrowRequest over me is what an operation's
plan lends.

An allocation lease's holder describes slots of an object in its fresh storage with temporary
footprints (spec §4.23; ADR-018 C.7; AllocationLease >> temporaryDisjointRangesOf:specifications:
and temporarySlotsOf:indices:): #range descriptors for indexed slots and #slot descriptors for a
named reference slot (first is its 1-based instVarAt: index, length 1). They are isTemporary,
lent through the ordinary borrow plans, never registrations (unregister: refuses them), released
with release while unused, and invalid once their lease returns — they never migrate to an
ancestor (§4.23.6). A temporary one keeps its object in my variable target, which is nil in every other, and
so it crosses no boundary."
Class {
	#name : #FootprintDescriptor,
	#superclass : #IdentityObject,
	#instVars : [ 'kind', 'region', 'target', 'first', 'length', 'parts' ],
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
FootprintDescriptor class >> new [
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
FootprintDescriptor class >> unionOf: footprints [
	"A union footprint over the given nonoverlapping footprints of one region or of one shared storage;
	InvalidFootprint when they overlap, belong to different ones or are invalid. footprints is an Array,
	read once, as at: reads it: AccessSuspended while it is lent exclusively. A union can be collected
	footprint by footprint, FootprintDescriptor unionOf: { union. next }; one within which unions lie more than
	eight deep is valid but not lent (InvalidFootprint). For many footprints make one union of all: each union
	keeps a list of what it is made of. A union crosses every boundary, as its parts do."
	<primitive: #footprintUnion>
	^ InvalidFootprint signal: 'cannot form a union: it takes an Array of valid footprints of one region or one shared storage that do not overlap'
]

{ #category : #accessing }
FootprintDescriptor >> kind [
	"#subregion, #range, #union, #region (a whole region) or #sharedStorage."
	^ kind
]

{ #category : #accessing }
FootprintDescriptor >> region [
	^ region
]

{ #category : #accessing }
FootprintDescriptor >> target [
	"The indexed object of a range, and a read-only SharedReference to the storage for the footprint of
	a whole shared storage: for the owner or manager, and for the holder of a live loan that covers me.
	OwnershipError for anybody else, since I grant nothing (§4.11.2). nil for every other footprint, and
	once my registration has ended or its owner has. For a range of a shared storage it is nil, too: a
	reference would reach the slots beside it."
	<primitive: #footprintTarget>
	^ target
]

{ #category : #accessing }
FootprintDescriptor >> first [
	^ first
]

{ #category : #accessing }
FootprintDescriptor >> length [
	^ length
]

{ #category : #accessing }
FootprintDescriptor >> parts [
	"The component footprints of a union, for everybody, or the members of a subregion as they were
	registered, for whoever target answers (OwnershipError for anybody else, nil once the registration
	has ended). A fresh Array each time, made in the process's own region whatever allocation domain is
	selected: storing into it changes nothing in me. nil otherwise."
	parts isNil ifTrue: [ ^ self members ].
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ Array withAll: parts ] ].
	^ Array withAll: parts
]

{ #category : #private }
FootprintDescriptor >> members [
	"The members of a subregion, for parts; nil for every other footprint."
	<primitive: #footprintMembers>
	^ nil
]

{ #category : #testing }
FootprintDescriptor >> isValid [
	"Whether the registration is still established (§4.13.4)."
	<primitive: #footprintIsValid>
	self primitiveFailed
]

{ #category : #testing }
FootprintDescriptor >> isRange [
	^ kind == #range
]

{ #category : #testing }
FootprintDescriptor >> isSubregion [
	^ kind == #subregion
]

{ #category : #testing }
FootprintDescriptor >> isWholeRegion [
	"Whether I cover a whole region (RegionControl >> wholeRegionFootprint)."
	^ kind == #region
]

{ #category : #testing }
FootprintDescriptor >> isSharedStorage [
	"Whether I cover every cell of a shared storage (SharedStorageControl >> footprint)."
	^ kind == #sharedStorage
]

{ #category : #testing }
FootprintDescriptor >> isSlot [
	"Whether I describe one named reference slot of an object (a temporary footprint, §4.23.3)."
	^ kind == #slot
]

{ #category : #testing }
FootprintDescriptor >> isTemporary [
	"Whether an allocation lease issued me (ADR-018 C.7): my second hidden slot names the issuing
	lease, nil for a registration (mt_core::layout::footprint_descriptor_object, LEASE)."
	^ (self basicAt: 2) notNil
]

{ #category : #printing }
FootprintDescriptor >> printOn: aStream [
	aStream nextPutAll: 'a FootprintDescriptor('; print: kind.
	(kind == #range or: [ kind == #slot ]) ifTrue: [ aStream space; print: first; nextPut: $/; print: length ].
	aStream nextPut: $)
]

{ #category : #'temporary footprints' }
FootprintDescriptor >> release [
	"Invalidate an unused temporary footprint (spec §4.23.6; ADR-018 C.7): its record is freed and
	its id answers invalid from then on. The holder of the issuing lease only (OwnershipError);
	BorrowConflict while it is lent — a release never revokes an active borrow —, InvalidFootprint
	for a registration or an invalid footprint."
	<primitive: #footprintRelease>
	^ self primitiveFailed
]
