"A constraint between two variables that can compute either from the other. direction is #forward if v2 is the output,
#backward if v1 is, and nil if I am not satisfied.
Ported from BinaryConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbBinaryConstraint,
	#superclass : #DbConstraint,
	#instVars : [ #v1, #v2, #direction ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #initialization }
DbBinaryConstraint >> initialize: aVariable var: anotherVariable strength: strengthSymbol [
	strength := DbStrength of: strengthSymbol.
	v1 := aVariable.
	v2 := anotherVariable.
	direction := nil.
	self addConstraint
]

{ #category : #'adding and removing' }
DbBinaryConstraint >> addToGraph [
	v1 addConstraint: self.
	v2 addConstraint: self.
	direction := nil
]

{ #category : #'adding and removing' }
DbBinaryConstraint >> removeFromGraph [
	v1 isNil ifFalse: [ v1 removeConstraint: self ].
	v2 isNil ifFalse: [ v2 removeConstraint: self ].
	direction := nil
]

{ #category : #'adding and removing' }
DbBinaryConstraint >> release [
	strength := nil.
	v1 := nil.
	v2 := nil.
	direction := nil
]

{ #category : #planning }
DbBinaryConstraint >> chooseMethod: mark [
	"With one variable marked, the other can be my output, or I can't be satisfied. With neither, the weaker one."
	v1 mark = mark ifTrue: [
		direction := (v2 mark ~= mark and: [ strength stronger: v2 walkStrength ]) ifTrue: [ #forward ] ifFalse: [ nil ].
		^ self ].
	v2 mark = mark ifTrue: [
		direction := (strength stronger: v1 walkStrength) ifTrue: [ #backward ] ifFalse: [ nil ].
		^ self ].
	(v1 walkStrength weaker: v2 walkStrength)
		ifTrue: [ direction := (strength stronger: v1 walkStrength) ifTrue: [ #backward ] ifFalse: [ nil ] ]
		ifFalse: [ direction := (strength stronger: v2 walkStrength) ifTrue: [ #forward ] ifFalse: [ nil ] ]
]

{ #category : #planning }
DbBinaryConstraint >> inputsDo: aBlock [
	direction == #forward ifTrue: [ aBlock value: v1 ] ifFalse: [ aBlock value: v2 ]
]

{ #category : #planning }
DbBinaryConstraint >> markUnsatisfied [
	direction := nil
]

{ #category : #planning }
DbBinaryConstraint >> output [
	^ direction == #forward ifTrue: [ v2 ] ifFalse: [ v1 ]
]

{ #category : #planning }
DbBinaryConstraint >> recalculate [
	| in out |
	in := direction == #forward ifTrue: [ v1 ] ifFalse: [ v2 ].
	out := direction == #forward ifTrue: [ v2 ] ifFalse: [ v1 ].
	out walkStrength: (strength weakest: in walkStrength).
	out stay: in stay.
	out stay ifTrue: [ self execute ]
]

{ #category : #testing }
DbBinaryConstraint >> isSatisfied [
	^ direction notNil
]
