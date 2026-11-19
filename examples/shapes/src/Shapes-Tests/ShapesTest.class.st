"The shapes' areas, their equality as values, the catalog its class side initialised in the
build's load step (ADR-035 B.7) and sealed, its local Unit, and the kernel extension
Integer >> isSquare."
Class {
	#name : #ShapesTest,
	#superclass : #TestCase,
	#category : 'Shapes-Tests'
}

{ #category : #tests }
ShapesTest >> testAreas [
	self assert: (Square side: 3) area equals: 9.
	self assert: (Rect width: 2 height: 5) area equals: 10.
	self assert: (Square side: 3) equals: (Square side: 3).
	self assert: (Rect width: 4 height: 4) isSquare.
	self deny: (Rect width: 4 height: 5) isSquare
]

{ #category : #tests }
ShapesTest >> testTheCatalogWasInitialisedAndSealed [
	self assert: ShapeCatalog kinds equals: #(#Square #Rect).
	self assert: (RuntimeDiagnostics isSealed: ShapeCatalog)
]

{ #category : #tests }
ShapesTest >> testTheUnitIsLocalToTheProcess [
	self assert: ShapeCatalog unit equals: 1.
	ShapeCatalog unit: 2.
	self assert: (ShapeCatalog square: 3) equals: (Square side: 6).
	self assert: [ ShapeCatalog unit ] future value equals: 1
]

{ #category : #tests }
ShapesTest >> testIntegersKnowTheirSquares [
	self assert: 9 isSquare.
	self assert: 0 isSquare.
	self deny: 8 isSquare.
	self deny: -4 isSquare
]
