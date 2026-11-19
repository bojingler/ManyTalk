"The catalog of the kinds of shapes. Its class side holds Kinds, a constant its class-side
initialize binds — in the build's load step, in an ordinary process after the kernel's boot
(ADR-035 B.7), then sealed —, and Unit, a local class variable: every process reads a unit of
its own, 1 until it stores another (ProcessLocal default: 1, built as classDefine builds a
run-time class's facility, ADR-021 C.8)."
Class {
	#name : #ShapeCatalog,
	#superclass : #IdentityObject,
	#classVars : [ 'Kinds', 'local Unit := 1' ],
	#category : 'Shapes'
}

{ #category : #'class initialization' }
ShapeCatalog class >> initialize [
	"Shareable data alone, as for a class defined in the image: a literal Array of Symbols."
	Kinds := #(#Square #Rect)
]

{ #category : #accessing }
ShapeCatalog class >> kinds [
	^ Kinds
]

{ #category : #accessing }
ShapeCatalog class >> unit [
	^ Unit
]

{ #category : #accessing }
ShapeCatalog class >> unit: aNumber [
	"This process's unit; every other process keeps its own."
	Unit := aNumber
]

{ #category : #'instance creation' }
ShapeCatalog class >> square: aNumber [
	"A square of aNumber units of this process."
	^ Square side: aNumber * Unit
]
