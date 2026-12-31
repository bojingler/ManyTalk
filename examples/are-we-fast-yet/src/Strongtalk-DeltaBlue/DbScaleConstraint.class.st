"v2 = v1 * scale + offset. Either v1 or v2 is computed; scale and offset are only read.
Ported from ScaleConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbScaleConstraint,
	#superclass : #DbBinaryConstraint,
	#instVars : [ #scale, #offset ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #'instance creation' }
DbScaleConstraint class >> var: src var: scale var: offset var: dst strength: strengthSymbol [
	^ self new initialize: src scale: scale offset: offset dst: dst strength: strengthSymbol
]

{ #category : #initialization }
DbScaleConstraint >> initialize: src scale: aVariable offset: anotherVariable dst: dst strength: strengthSymbol [
	scale := aVariable.
	offset := anotherVariable.
	self initialize: src var: dst strength: strengthSymbol
]

{ #category : #'adding and removing' }
DbScaleConstraint >> addToGraph [
	v1 addConstraint: self.
	v2 addConstraint: self.
	scale addConstraint: self.
	offset addConstraint: self.
	direction := nil
]

{ #category : #'adding and removing' }
DbScaleConstraint >> removeFromGraph [
	v1 isNil ifFalse: [ v1 removeConstraint: self ].
	v2 isNil ifFalse: [ v2 removeConstraint: self ].
	scale isNil ifFalse: [ scale removeConstraint: self ].
	offset isNil ifFalse: [ offset removeConstraint: self ].
	direction := nil
]

{ #category : #'adding and removing' }
DbScaleConstraint >> release [
	super release.
	scale := nil.
	offset := nil
]

{ #category : #planning }
DbScaleConstraint >> execute [
	direction == #forward
		ifTrue: [ v2 value: v1 value * scale value + offset value ]
		ifFalse: [ v1 value: v2 value - offset value // scale value ]
]

{ #category : #planning }
DbScaleConstraint >> inputsDo: aBlock [
	aBlock value: (direction == #forward ifTrue: [ v1 ] ifFalse: [ v2 ]).
	aBlock value: scale.
	aBlock value: offset
]

{ #category : #planning }
DbScaleConstraint >> recalculate [
	| in out |
	in := direction == #forward ifTrue: [ v1 ] ifFalse: [ v2 ].
	out := direction == #forward ifTrue: [ v2 ] ifFalse: [ v1 ].
	out walkStrength: (strength weakest: in walkStrength).
	out stay: (in stay and: [ scale stay and: [ offset stay ] ]).
	out stay ifTrue: [ self execute ]
]
