"A variable that is changed from outside.
Ported from EditConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbEditConstraint,
	#superclass : #DbUnaryConstraint,
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #planning }
DbEditConstraint >> execute [
	"There is nothing to compute."
]

{ #category : #testing }
DbEditConstraint >> isInput [
	^ true
]
