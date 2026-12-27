"The fixture of example 26 (spec §20.13.2's required executable counterexample; E-33.6-26), with
the concrete selectors §20.13.2 asks for ('The corpus must provide concrete selectors for the
fixture and complete plan'). new creates it outside any transaction, managed by the calling
process:

- storage: a read-write shared reference to a fresh SharedStorage of two slots, which every
  execution reads and writes with at: and at:put:, one shared access each (§4.14.3);
- slotFootprints: registered singleton footprints for slots 1 and 2 (the storage's control,
  registerDisjointRanges:, §4.14.1), in slot order;
- disjointPlan: the complete disjoint plan granting slot 1 exclusively to the first callback
  (C0) and slot 2 exclusively to the second (C1) — BorrowRequest exclusiveEach:, every grant
  accepted at the operation's admission, before either callback begins (§4.16.3);
- sequentialPlan: the remedy of §20.13.3 for a program that needs both callbacks to access slot
  2, explicit sequential lending of the slot.

The conformance test of the same counterexample (R-20.13.2-01) has a fixture of its own,
ConformanceAuthorityPlanFixture, built the same way: the example depends on no conformance
package."
Class {
	#name : #ExampleTwoSlotStorage,
	#superclass : #IdentityObject,
	#instVars : [ 'storage', 'slotFootprints', 'disjointPlan' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleTwoSlotStorage class >> new [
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
ExampleTwoSlotStorage >> setStorage: aSharedReference slotFootprints: footprints disjointPlan: aPlan [
	storage := aSharedReference.
	slotFootprints := footprints.
	disjointPlan := aPlan
]

{ #category : #accessing }
ExampleTwoSlotStorage >> storage [
	"The read-write shared reference to the two slots, read and written with at: and at:put:."
	^ storage
]

{ #category : #accessing }
ExampleTwoSlotStorage >> slotFootprints [
	"The registered singleton footprints of slots 1 and 2, in slot order."
	^ slotFootprints
]

{ #category : #accessing }
ExampleTwoSlotStorage >> disjointPlan [
	"The complete disjoint plan: slot 1 exclusively to the first callback (C0), slot 2 to the
	second (C1)."
	^ disjointPlan
]

{ #category : #accessing }
ExampleTwoSlotStorage >> sequentialPlan [
	"Explicit sequential lending of slot 2 (BorrowRequest sequential:, §4.16.4): to each callback
	in turn, in input order, the next one's grant only once the previous one's has returned —
	§20.13.3's remedy for a program that needs both callbacks to access the slot."
	^ BorrowRequest sequential: (slotFootprints at: 2)
]
