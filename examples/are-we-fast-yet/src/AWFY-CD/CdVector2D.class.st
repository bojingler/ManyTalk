"A point of the plane, a value.
Ported from CD/Vector2D.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdVector2D,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#category : 'AWFY-CD'
}

{ #category : #'instance creation' }
CdVector2D class >> x: anX y: aY [
	^ self basicNew initializeX: anX y: aY; complete
]

{ #category : #initialization }
CdVector2D >> initializeX: anX y: aY [
	x := anX.
	y := aY
]

{ #category : #accessing }
CdVector2D >> x [
	^ x
]

{ #category : #accessing }
CdVector2D >> y [
	^ y
]

{ #category : #arithmetic }
CdVector2D >> plus: other [
	^ CdVector2D x: x + other x y: y + other y
]

{ #category : #arithmetic }
CdVector2D >> minus: other [
	^ CdVector2D x: x - other x y: y - other y
]

{ #category : #comparing }
CdVector2D >> compareTo: other [
	| result |
	result := self compare: x and: other x.
	result ~= 0 ifTrue: [ ^ result ].
	^ self compare: y and: other y
]

{ #category : #comparing }
CdVector2D >> compare: a and: b [
	"NaN counts as smaller than every number."
	a = b ifTrue: [ ^ 0 ].
	a < b ifTrue: [ ^ -1 ].
	a > b ifTrue: [ ^ 1 ].
	a = a ifTrue: [ ^ 1 ].
	^ -1
]
