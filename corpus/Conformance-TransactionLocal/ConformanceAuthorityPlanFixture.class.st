"The fixture of §20.13.2's required executable counterexample (R-20.13.2-01; ADR-020 I.2; the
selectors are corpus choices, §20.13.2: 'The corpus must provide concrete selectors for the
fixture and complete plan'), created outside the transaction by its manager:

- storage: a read-write shared reference to a fresh SharedStorage of two slots, which every execution
  reads and writes with at: and at:put:, one shared access each (§4.14.3);
- slotFootprints: registered singleton footprints for slots 1 and 2 (registerDisjointRanges: of the
  storage's control, §4.14.1);
- disjointPlan: the complete disjoint plan granting slot 1 exclusively to C0 and slot 2 to C1
  (BorrowRequest exclusiveEach:, §4.16.3) — ManyTalk's one under: argument for §20.13.2's
  snapshotting: #(storage) borrowing: disjointPlan (ADR-013; storage, an immutable binding, is
  captured without a plan entry, ADR-012)."
Class {
	#name : #ConformanceAuthorityPlanFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'storage', 'slotFootprints', 'disjointPlan' ],
	#category : 'Conformance-TransactionLocal'
}

{ #category : #'instance creation' }
ConformanceAuthorityPlanFixture class >> new [
	"A fresh fixture, managed by the calling process: the two-slot storage, the slots' registered
	singleton footprints and the complete disjoint plan."
	| control footprints |
	control := SharedStorage managedSize: 2 initial: nil.
	footprints := control registerDisjointRanges: #( #(1 1) #(2 1) ).
	^ self basicNew
		setStorage: control readWrite
		slotFootprints: footprints
		disjointPlan: (BorrowRequest exclusiveEach: footprints)
]

{ #category : #initialization }
ConformanceAuthorityPlanFixture >> setStorage: aSharedReference slotFootprints: footprints disjointPlan: aPlan [
	storage := aSharedReference.
	slotFootprints := footprints.
	disjointPlan := aPlan
]

{ #category : #accessing }
ConformanceAuthorityPlanFixture >> storage [
	"The read-write shared reference to the two slots, read and written with at: and at:put:."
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
