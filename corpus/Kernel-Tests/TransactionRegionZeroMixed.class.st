"Fixture of the region-0 cases of TransactionTest and TransactionLitmusTest (spec §3.4.1,
§4.9.1, §4.14; ADR-019 D.1, D.2, D.7; slice WS-T2.2): region-0 objects and a mix of the three
kinds of orec. Slots, a constant, holds an Array the boot process allocated — a region-0 object,
whose slots are shared locations under their stripes (slots answers it, so the Array itself is a
litmus shapes' storage) —; Cells, a constant too, a SharedStorage the boot phase created, whose
cells keep their inline orecs; Flag is a var class variable under its binding's own orec. The class
side answers at: and at:put: over one location of each kind, as the litmus shapes read a
SharedReference: 1 is Flag (a binding), 2 is slot 2 of Slots (a stripe), 3 is cell 1 of Cells
(a cell). at:put: is Flag's writer (ADR-014); reset puts every location back to 0."
Class {
	#name : #TransactionRegionZeroMixed,
	#superclass : #IdentityObject,
	#classVars : [ 'var Flag', 'Slots', 'Cells' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TransactionRegionZeroMixed class >> initialize [
	"Boot phase: the binding at 0, the Array and the storage allocated by the boot process."
	Flag := 0.
	Slots := Array with: 0 with: 0 with: 0.
	Cells := SharedStorage size: 1 initial: 0
]

{ #category : #'instance creation' }
TransactionRegionZeroMixed class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
TransactionRegionZeroMixed class >> slots [
	"The Array the boot process allocated: a region-0 object, its slots under their stripes."
	^ Slots
]

{ #category : #accessing }
TransactionRegionZeroMixed class >> at: anIndex [
	"Flag (a binding), slot 2 of Slots (a stripe) or cell 1 of Cells (a cell)."
	anIndex = 1 ifTrue: [ ^ Flag ].
	anIndex = 2 ifTrue: [ ^ Slots at: 2 ].
	^ Cells at: 1
]

{ #category : #accessing }
TransactionRegionZeroMixed class >> at: anIndex put: anObject [
	"Flag's writer (ADR-014), and the stores into the Array and the storage."
	anIndex = 1 ifTrue: [ ^ Flag := anObject ].
	anIndex = 2 ifTrue: [ ^ Slots at: 2 put: anObject ].
	^ Cells at: 1 put: anObject
]

{ #category : #accessing }
TransactionRegionZeroMixed class >> reset [
	"Every location back to 0, by ordinary writes: the binding, the Array's three slots, the
	cell."
	Flag := 0.
	1 to: 3 do: [ :i | Slots at: i put: 0 ].
	Cells at: 1 put: 0
]
