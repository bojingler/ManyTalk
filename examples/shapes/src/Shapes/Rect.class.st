"A rectangle with a width and a height, a value."
Class {
	#name : #Rect,
	#superclass : #Shape,
	#kind : #value,
	#fields : [ #width, #height ],
	#constraints : { #width : #number, #height : #number },
	#category : 'Shapes'
}

{ #category : #'instance creation' }
Rect class >> width: aWidth height: aHeight [
	^ self basicNew setWidth: aWidth height: aHeight; complete
]

{ #category : #initialization }
Rect >> setWidth: aWidth height: aHeight [
	width := aWidth.
	height := aHeight
]

{ #category : #measuring }
Rect >> area [
	^ width * height
]

{ #category : #testing }
Rect >> isSquare [
	^ width = height
]
