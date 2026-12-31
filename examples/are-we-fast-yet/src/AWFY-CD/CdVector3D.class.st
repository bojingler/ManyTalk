"A point in space, a value.
Ported from CD/Vector3D.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdVector3D,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y, #z ],
	#category : 'AWFY-CD'
}

{ #category : #'instance creation' }
CdVector3D class >> x: anX y: aY z: aZ [
	^ self basicNew initializeX: anX y: aY z: aZ; complete
]

{ #category : #initialization }
CdVector3D >> initializeX: anX y: aY z: aZ [
	x := anX.
	y := aY.
	z := aZ
]

{ #category : #accessing }
CdVector3D >> x [
	^ x
]

{ #category : #accessing }
CdVector3D >> y [
	^ y
]

{ #category : #accessing }
CdVector3D >> z [
	^ z
]

{ #category : #arithmetic }
CdVector3D >> plus: other [
	^ CdVector3D x: x + other x y: y + other y z: z + other z
]

{ #category : #arithmetic }
CdVector3D >> minus: other [
	^ CdVector3D x: x - other x y: y - other y z: z - other z
]

{ #category : #arithmetic }
CdVector3D >> dot: other [
	^ x * other x + (y * other y) + (z * other z)
]

{ #category : #arithmetic }
CdVector3D >> times: amount [
	^ CdVector3D x: x * amount y: y * amount z: z * amount
]

{ #category : #arithmetic }
CdVector3D >> squaredMagnitude [
	^ self dot: self
]

{ #category : #arithmetic }
CdVector3D >> magnitude [
	^ self squaredMagnitude sqrt
]
