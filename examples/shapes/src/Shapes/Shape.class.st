"A shape: a value with an area. Abstract: Square and Rect are the shapes there are."
Class {
	#name : #Shape,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Shapes'
}

{ #category : #measuring }
Shape >> area [
	^ self subclassResponsibility
]

{ #category : #testing }
Shape >> isSquare [
	"Whether the shape is a square: its area a square number and its sides equal."
	^ false
]
