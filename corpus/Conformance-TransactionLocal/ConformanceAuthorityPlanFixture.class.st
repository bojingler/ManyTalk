"The fixture of §20.13.2's required executable counterexample (R-20.13.2-01; ADR-020 I.2; the
selectors are corpus choices, §20.13.2: 'The corpus must provide concrete selectors for the
fixture and complete plan'), created outside the transaction by its manager:

- storage: two shared reference slots — slots 1 and 2 of an Array allocated in a fresh shared
  region, which every execution reads and writes with at: and at:put:, one shared access each
  (§4.14.5);
- slotFootprints: registered singleton footprints for slots 1 and 2 (registerRangeOf:from:length:
  of the region's control, §4.13.3);
- disjointPlan: the complete disjoint plan granting slot 1 exclusively to C0 and slot 2 to C1
  (BorrowRequest exclusiveEach:, §4.16.3) — ManyTalk's one under: argument for §20.13.2's
  snapshotting: #(storage) borrowing: disjointPlan (ADR-013; storage, an immutable binding, is
  captured without a plan entry, ADR-012).

The specification names the storage 'a read-write shared reference', ManyTalk's SharedReference to
a SharedStorage; but a SharedStorage lends only its whole footprint (SharedStorageControl >>
footprint; ADR-018 B.5, its question 7 closed 'whole storage only') and no slice of ADR-020 S
registers a cell of one, so the fixture takes the two slots of a shared region's object, whose
registered ranges a plan lends as it would a storage's cells. The specification means a storage's own slots (§4.14.1, the
administrator's decision D247), so R-20.13.2-01 waits for them as a known deviation. Once a
SharedStorage has singleton footprints, only the fixture's constructor changes, not the test's body."
Class {
	#name : #ConformanceAuthorityPlanFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'region', 'storage', 'slotFootprints', 'disjointPlan' ],
	#category : 'Conformance-TransactionLocal'
}

{ #category : #'instance creation' }
ConformanceAuthorityPlanFixture class >> new [
	"A fresh fixture, managed by the calling process: a shared region holding the two-slot storage,
	the slots' registered singleton footprints and the complete disjoint plan."
	| shared slots footprints |
	shared := SharedRegion create.
	slots := shared allocateDuring: [ Array new: 2 ].
	footprints := Array
		with: (shared control registerRangeOf: slots from: 1 length: 1)
		with: (shared control registerRangeOf: slots from: 2 length: 1).
	^ self basicNew
		setRegion: shared
		storage: slots
		slotFootprints: footprints
		disjointPlan: (BorrowRequest exclusiveEach: footprints)
]

{ #category : #initialization }
ConformanceAuthorityPlanFixture >> setRegion: aSharedRegion storage: anArray slotFootprints: footprints disjointPlan: aPlan [
	region := aSharedRegion.
	storage := anArray.
	slotFootprints := footprints.
	disjointPlan := aPlan
]

{ #category : #accessing }
ConformanceAuthorityPlanFixture >> storage [
	"The two shared reference slots, read and written with at: and at:put:."
	^ storage
]

{ #category : #accessing }
ConformanceAuthorityPlanFixture >> slotFootprints [
	"The registered singleton footprints of slots 1 and 2, in slot order."
	^ slotFootprints
]

{ #category : #accessing }
ConformanceAuthorityPlanFixture >> disjointPlan [
	"The complete disjoint plan: slot 1 exclusively to the first callback (C0), slot 2 to the
	second (C1)."
	^ disjointPlan
]

{ #category : #accessing }
ConformanceAuthorityPlanFixture >> region [
	"The shared region the storage lives in."
	^ region
]
