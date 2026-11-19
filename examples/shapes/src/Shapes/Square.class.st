"A square with a side length, a value: two squares of one side are equal."
Class {
	#name : #Square,
	#superclass : #Shape,
	#kind : #value,
	#fields : [ #side ],
	#constraints : { #side : #number },
	#category : 'Shapes'
}

{ #category : #'instance creation' }
Square class >> side: aNumber [
	^ self basicNew setSide: aNumber; complete
]

{ #category : #initialization }
Square >> setSide: aNumber [
	side := aNumber
]

{ #category : #accessing }
Square >> side [
	^ side
]

{ #category : #measuring }
Square >> area [
	^ side * side
]

{ #category : #testing }
Square >> isSquare [
	^ true
]
