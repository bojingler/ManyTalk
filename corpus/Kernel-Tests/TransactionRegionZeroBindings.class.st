"Fixture of the region-0 cases of TransactionTest and TransactionLitmusTest (spec §3.4.1,
§4.9.1; ADR-019 D.1, D.2, D.7; slice WS-T2.2): three var class variables, X, Y and Start, each a
region-0 location under its binding's own orec — ordinary accesses run the versioned protocol over
it, transactional ones read with a read-set entry of the binding and write into the redo buffer
the commit publishes. The class side answers at: and at:put: over them as the litmus shapes read
the cells of a SharedReference (1 is X, 2 is Y, 3 is Start), so that the class itself is the
shapes' storage; at:put: is the variables' writer (ADR-014), and reset binds all three to 0."
Class {
	#name : #TransactionRegionZeroBindings,
	#superclass : #IdentityObject,
	#classVars : [ 'var X', 'var Y', 'var Start' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TransactionRegionZeroBindings class >> initialize [
	"Boot phase: the three bindings start at 0."
	X := 0.
	Y := 0.
	Start := 0
]

{ #category : #'instance creation' }
TransactionRegionZeroBindings class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
TransactionRegionZeroBindings class >> at: anIndex [
	"X, Y or Start: a read of a var binding under its own orec (ADR-019 D.1)."
	anIndex = 1 ifTrue: [ ^ X ].
	anIndex = 2 ifTrue: [ ^ Y ].
	^ Start
]

{ #category : #accessing }
TransactionRegionZeroBindings class >> at: anIndex put: anObject [
	"The variables' writer (ADR-014): a write of a var binding, validated for repeated sharing."
	anIndex = 1 ifTrue: [ ^ X := anObject ].
	anIndex = 2 ifTrue: [ ^ Y := anObject ].
	^ Start := anObject
]

{ #category : #accessing }
TransactionRegionZeroBindings class >> reset [
	"Every variable back to 0, by ordinary writes."
	1 to: 3 do: [ :i | self at: i put: 0 ]
]
