"Fixture of ClassSideStateTest (ADR-014): one class variable and one class-side instance variable
of each kind. Limit and origin are constants: the class-side initialize binds them in the boot
phase and Smalltalk bootstrapSeal seals them, so no method assigns them anywhere else
(ClassSideStateTest tries with doits and reflection). Hits and visits are declared var: shared
cells whose writer is ClassSideStateTest, through hits: and visits:, with shareable values only
(ADR-011 E.3). ClassSideStateFixtureChild shares the class variables and has slots of its own
for the class-side instance variables."
Class {
	#name : #ClassSideStateFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'Limit', 'var Hits' ],
	#classInstVars : [ 'origin', 'var visits' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
ClassSideStateFixture class >> initialize [
	"Boot phase (Smalltalk bootstrapClasses): the constants and the first values of the cells."
	Limit := 10.
	Hits := 0.
	origin := #boot.
	visits := 0
]

{ #category : #accessing }
ClassSideStateFixture class >> limit [
	^ Limit
]

{ #category : #accessing }
ClassSideStateFixture class >> hits [
	^ Hits
]

{ #category : #accessing }
ClassSideStateFixture class >> hits: anObject [
	"The writer of the var class variable (ClassSideStateTest)."
	Hits := anObject
]

{ #category : #accessing }
ClassSideStateFixture class >> origin [
	^ origin
]

{ #category : #accessing }
ClassSideStateFixture class >> visits [
	^ visits
]

{ #category : #accessing }
ClassSideStateFixture class >> visits: anObject [
	"The writer of the var class-side instance variable (ClassSideStateTest); every class of the
	hierarchy has a slot of its own."
	visits := anObject
]

{ #category : #accessing }
ClassSideStateFixture >> limit [
	"The constant, read from the instance side: a plain load of a sealed binding."
	^ Limit
]
