"A variable: its value, the constraints that name it, and the one that determines it now, or nil. walkStrength is
the strength of the weakest constraint that would have to give way for a change of me; stay says that I am constant
while a plan runs; mark is the planner's.
Ported from Variable.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #DbVariable,
	#superclass : #IdentityObject,
	#instVars : [ #value, #constraints, #determinedBy, #walkStrength, #stay, #mark ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #'instance creation' }
DbVariable class >> value: aValue [
	^ self new value: aValue; yourself
]

{ #category : #initialization }
DbVariable >> initialize [
	value := 0.
	constraints := SomVector new: 2.
	determinedBy := nil.
	walkStrength := DbStrength absoluteWeakest.
	stay := true.
	mark := 0
]

{ #category : #initialization }
DbVariable >> release [
	"Forget my constraints."
	self initialize
]

{ #category : #accessing }
DbVariable >> addConstraint: aConstraint [
	constraints append: aConstraint
]

{ #category : #accessing }
DbVariable >> removeConstraint: aConstraint [
	constraints remove: aConstraint.
	determinedBy == aConstraint ifTrue: [ determinedBy := nil ]
]

{ #category : #accessing }
DbVariable >> constraints [
	^ constraints
]

{ #category : #accessing }
DbVariable >> determinedBy [
	^ determinedBy
]

{ #category : #accessing }
DbVariable >> determinedBy: aConstraint [
	determinedBy := aConstraint
]

{ #category : #accessing }
DbVariable >> mark [
	^ mark
]

{ #category : #accessing }
DbVariable >> mark: aNumber [
	mark := aNumber
]

{ #category : #accessing }
DbVariable >> stay [
	^ stay
]

{ #category : #accessing }
DbVariable >> stay: aBoolean [
	stay := aBoolean
]

{ #category : #accessing }
DbVariable >> value [
	^ value
]

{ #category : #accessing }
DbVariable >> value: anObject [
	value := anObject
]

{ #category : #accessing }
DbVariable >> walkStrength [
	^ walkStrength
]

{ #category : #accessing }
DbVariable >> walkStrength: aStrength [
	walkStrength := aStrength
]

{ #category : #changing }
DbVariable >> setValue: aValue strength: strengthSymbol [
	"Give me aValue, if no stronger constraint is against it."
	| editConstraint |
	editConstraint := DbEditConstraint var: self strength: strengthSymbol.
	editConstraint isSatisfied ifTrue: [
		self value: aValue.
		DbPlanner propagateFrom: self ].
	editConstraint destroyConstraint
]

{ #category : #constraining }
DbVariable >> requireEquals: aVariable [
	^ DbEqualityConstraint var: self var: aVariable strength: #required
]

{ #category : #constraining }
DbVariable >> defaultStay [
	^ DbStayConstraint var: self strength: #default
]

{ #category : #constraining }
DbVariable >> strongDefaultStay [
	^ DbStayConstraint var: self strength: #strongDefault
]
