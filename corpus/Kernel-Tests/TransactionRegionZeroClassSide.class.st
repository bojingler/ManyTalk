"Fixture of the region-0 cases of TransactionTest and TransactionLitmusTest (spec §3.4.1,
§4.9.1; ADR-019 D.1, D.2, D.7; slice WS-T2.2): three var class-instance variables, x, y and start
— slots of the class object, region-0 locations each under its stripe of the session's striped
orec table, at mix(identity hash, slot). The class side answers at: and at:put: over them as the
litmus shapes read the cells of a SharedReference (1 is x, 2 is y, 3 is start); at:put: is their
writer (ADR-014), and reset puts all three back to 0. Consecutive slots of one object take
consecutive stripes, so the three never share one."
Class {
	#name : #TransactionRegionZeroClassSide,
	#superclass : #IdentityObject,
	#classInstVars : [ 'var x', 'var y', 'var start' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TransactionRegionZeroClassSide class >> initialize [
	"Boot phase: the three slots start at 0."
	x := 0.
	y := 0.
	start := 0
]

{ #category : #'instance creation' }
TransactionRegionZeroClassSide class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
TransactionRegionZeroClassSide class >> at: anIndex [
	"x, y or start: a read of a class-side var slot under its stripe (ADR-019 D.1)."
	anIndex = 1 ifTrue: [ ^ x ].
	anIndex = 2 ifTrue: [ ^ y ].
	^ start
]

{ #category : #accessing }
TransactionRegionZeroClassSide class >> at: anIndex put: anObject [
	"The slots' writer (ADR-014): a write of a class-side var slot, validated for repeated
	sharing."
	anIndex = 1 ifTrue: [ ^ x := anObject ].
	anIndex = 2 ifTrue: [ ^ y := anObject ].
	^ start := anObject
]

{ #category : #accessing }
TransactionRegionZeroClassSide class >> reset [
	"Every slot back to 0, by ordinary writes."
	1 to: 3 do: [ :i | self at: i put: 0 ]
]
