"Two variables with the same value.
Ported from EqualityConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbEqualityConstraint,
	#superclass : #DbBinaryConstraint,
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #'instance creation' }
DbEqualityConstraint class >> var: aVariable var: anotherVariable strength: strengthSymbol [
	^ self new initialize: aVariable var: anotherVariable strength: strengthSymbol
]

{ #category : #planning }
DbEqualityConstraint >> execute [
	direction == #forward ifTrue: [ v2 value: v1 value ] ifFalse: [ v1 value: v2 value ]
]
