"Fixture of the shared-region cases of TransactionLitmusTest and SharedCellLitmusTest (spec
§4.14.5, §3.3-3.4; ADR-019 J.3, J.5; slice WS-A9.4): three objects of one shared region, each an
Array of one slot, read and written through at: and at:put: as the litmus shapes read a
SharedReference — location k is slot 1 of the k-th object, a location of an object of its own
under its stripe. in: allocates the fixture in the region too, so that the shapes' futures
capture it as a shared region's object, which is admissible for repeated sharing (§4.14.5,
§7.5); its own slots are shared locations as well, written once by its constructor."
Class {
	#name : #TransactionSharedRegionCells,
	#superclass : #IdentityObject,
	#instVars : [ 'first', 'second', 'third' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
TransactionSharedRegionCells class >> in: aSharedRegion [
	"Three fresh objects of aSharedRegion holding 0, and the fixture over them, all allocated in
	the region."
	^ aSharedRegion allocateDuring: [
		self new
			setFirst: (Array with: 0)
			second: (Array with: 0)
			third: (Array with: 0) ]
]

{ #category : #initialization }
TransactionSharedRegionCells >> setFirst: aFirst second: aSecond third: aThird [
	first := aFirst.
	second := aSecond.
	third := aThird
]

{ #category : #accessing }
TransactionSharedRegionCells >> objectAt: anIndex [
	"The object of location anIndex."
	anIndex = 1 ifTrue: [ ^ first ].
	anIndex = 2 ifTrue: [ ^ second ].
	^ third
]

{ #category : #accessing }
TransactionSharedRegionCells >> at: anIndex [
	^ (self objectAt: anIndex) at: 1
]

{ #category : #accessing }
TransactionSharedRegionCells >> at: anIndex put: anObject [
	^ (self objectAt: anIndex) at: 1 put: anObject
]
