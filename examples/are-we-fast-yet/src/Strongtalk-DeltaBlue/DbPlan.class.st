"Constraints that, executed in this order, carry a change of the inputs through all variables that depend on them.
Ported from Plan.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #DbPlan,
	#superclass : #SomVector,
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #running }
DbPlan >> execute [
	self forEach: [ :each | each execute ]
]
