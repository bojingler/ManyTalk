"A variable that should stay as it is. What depends on it alone can be computed once, while the plan is made.
Ported from StayConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbStayConstraint,
	#superclass : #DbUnaryConstraint,
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #planning }
DbStayConstraint >> execute [
	"There is nothing to compute."
]
