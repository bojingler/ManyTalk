"I identify registered storage (spec §4.13.1): a whole registered subregion (#subregion), a
registered range of logical slots within one indexed object (#range), or a finite union of
nonoverlapping footprints (#union) — and, for lending (ADR-018 B.3, B.5), a whole region
(#region, RegionControl >> wholeRegionFootprint) or every cell of a shared storage
(#sharedStorage, SharedStorageControl >> footprint, my target a read-only SharedReference to it).
I denote storage, not a transitive object graph; following a reference out of me needs separate
authority. A structural mutation that cannot preserve a registration invalidates its descriptor
atomically; using an invalid descriptor fails with InvalidFootprint (§4.13.4), and isValid
reports the current state. I am an immutable-content identity object created by the runtime (or,
for a union, by unionOf:); I grant nothing (§4.11.2), so I cross boundaries, and a BorrowRequest
over me is what an operation's plan lends."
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
	"A union footprint over the given nonoverlapping footprints of one region; InvalidFootprint
	when they overlap, belong to different regions or are invalid."
	<primitive: #footprintUnion>
	^ InvalidFootprint signal: 'cannot form a union of ', footprints printString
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
	"The indexed object of a range footprint; nil otherwise."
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
	"The component footprints of a union; nil otherwise."
	^ parts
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

{ #category : #printing }
FootprintDescriptor >> printOn: aStream [
	aStream nextPutAll: 'a FootprintDescriptor('; print: kind.
	kind == #range ifTrue: [ aStream space; print: first; nextPut: $/; print: length ].
	aStream nextPut: $)
]

{ #category : #'temporary footprints' }
FootprintDescriptor >> release [
	"Invalidate an unused temporary footprint (spec §4.23; ADR-018 C.7): its record is freed and
	its id answers invalid from then on. BorrowConflict while it is lent, InvalidFootprint for a
	registration or an invalid footprint. Not available before WS-A8."
	<primitive: #footprintRelease>
	^ self error: 'FootprintDescriptor release is not available yet (primitive #footprintRelease, ADR-018 C.7)'
]
