"The bounds of the space that CD watches, and the size of the squares it is divided into.
Ported from CD/Constants.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdConstants,
	#superclass : #ValueObject,
	#kind : #abstract,
	#classVars : [ 'Horizontal', 'Vertical' ],
	#category : 'AWFY-CD'
}

{ #category : #'class initialization' }
CdConstants class >> initialize [
	Horizontal := CdVector2D x: self goodVoxelSize y: 0.0.
	Vertical := CdVector2D x: 0.0 y: self goodVoxelSize
]

{ #category : #constants }
CdConstants class >> minX [
	^ 0.0
]

{ #category : #constants }
CdConstants class >> minY [
	^ 0.0
]

{ #category : #constants }
CdConstants class >> maxX [
	^ 1000.0
]

{ #category : #constants }
CdConstants class >> maxY [
	^ 1000.0
]

{ #category : #constants }
CdConstants class >> minZ [
	^ 0.0
]

{ #category : #constants }
CdConstants class >> maxZ [
	^ 10.0
]

{ #category : #constants }
CdConstants class >> proximityRadius [
	^ 1.0
]

{ #category : #constants }
CdConstants class >> goodVoxelSize [
	"Twice the proximityRadius."
	^ 2.0
]

{ #category : #constants }
CdConstants class >> horizontal [
	^ Horizontal
]

{ #category : #constants }
CdConstants class >> vertical [
	^ Vertical
]
