"I am a point of the plane, x@y: a value of two coordinates, usually Numbers (decision 7 of the
library audit; slice WS-L1a). Number >> @ makes me: 3@4 is Point x: 3 y: 4. Being a value I have
no setters, and = and hash are the descriptor's, by x and y (spec §1.4, §1.7): 3@4 = (3.0@4.0)
as 3 = 3.0. My arithmetic + - * / combines two Points coordinate by coordinate and a Point with a
Number as with the Point of that Number twice (asPoint); dist: is the Euclidean distance. I print
as 3@4, a negative y after a space (3@ -4), so that the text reads back as the same Point."
Class {
	#name : #Point,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#equalityKey : [ #x, #y ],
	#category : 'Kernel-Values'
}

{ #category : #'instance creation' }
Point class >> x: xValue y: yValue [
	^ self basicNew setX: xValue y: yValue; complete
]

{ #category : #accessing }
Point >> x [
	^ x
]

{ #category : #accessing }
Point >> y [
	^ y
]

{ #category : #initialization }
Point >> setX: xValue y: yValue [
	x := xValue.
	y := yValue
]

{ #category : #converting }
Point >> asPoint [
	^ self
]

{ #category : #arithmetic }
Point >> + arg [
	"The sum, coordinate by coordinate; a Number is added to both coordinates."
	| other |
	other := arg asPoint.
	^ Point x: x + other x y: y + other y
]

{ #category : #arithmetic }
Point >> - arg [
	"The difference, coordinate by coordinate; a Number is subtracted from both coordinates."
	| other |
	other := arg asPoint.
	^ Point x: x - other x y: y - other y
]

{ #category : #arithmetic }
Point >> * arg [
	"The product, coordinate by coordinate; a Number scales both coordinates."
	| other |
	other := arg asPoint.
	^ Point x: x * other x y: y * other y
]

{ #category : #arithmetic }
Point >> / arg [
	"The quotient, coordinate by coordinate; a Number divides both coordinates."
	| other |
	other := arg asPoint.
	^ Point x: x / other x y: y / other y
]

{ #category : #'point functions' }
Point >> dist: aPoint [
	"The Euclidean distance to aPoint, a Float."
	| dx dy |
	dx := aPoint x - x.
	dy := aPoint y - y.
	^ (dx * dx + (dy * dy)) sqrt
]

{ #category : #printing }
Point >> printOn: aStream [
	aStream print: x; nextPut: $@.
	(y isNumber and: [ y negative ]) ifTrue: [ aStream nextPut: Character space ].
	aStream print: y
]
