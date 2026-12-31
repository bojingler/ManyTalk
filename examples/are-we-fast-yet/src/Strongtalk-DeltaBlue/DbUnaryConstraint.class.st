"A constraint on one variable.
Ported from UnaryConstraint.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #DbUnaryConstraint,
	#superclass : #DbConstraint,
	#instVars : [ #output, #satisfied ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #'instance creation' }
DbUnaryConstraint class >> var: aVariable strength: strengthSymbol [
	"Answer a new constraint on aVariable, tried at once."
	^ self new initialize: aVariable strength: strengthSymbol
]

{ #category : #initialization }
DbUnaryConstraint >> initialize: aVariable strength: strengthSymbol [
	strength := DbStrength of: strengthSymbol.
	output := aVariable.
	satisfied := false.
	self addConstraint
]

{ #category : #'adding and removing' }
DbUnaryConstraint >> addToGraph [
	output addConstraint: self.
	satisfied := false
]

{ #category : #'adding and removing' }
DbUnaryConstraint >> removeFromGraph [
	output isNil ifFalse: [ output removeConstraint: self ].
	satisfied := false
]

{ #category : #'adding and removing' }
DbUnaryConstraint >> release [
	strength := nil.
	output := nil.
	satisfied := false
]

{ #category : #planning }
DbUnaryConstraint >> chooseMethod: mark [
	satisfied := output mark ~= mark and: [ strength stronger: output walkStrength ]
]

{ #category : #planning }
DbUnaryConstraint >> inputsDo: aBlock [
	"I have none."
]

{ #category : #planning }
DbUnaryConstraint >> markUnsatisfied [
	satisfied := false
]

{ #category : #planning }
DbUnaryConstraint >> output [
	^ output
]

{ #category : #planning }
DbUnaryConstraint >> recalculate [
	output walkStrength: strength.
	output stay: self isInput not.
	output stay ifTrue: [ self execute ]
]

{ #category : #testing }
DbUnaryConstraint >> isSatisfied [
	^ satisfied
]
