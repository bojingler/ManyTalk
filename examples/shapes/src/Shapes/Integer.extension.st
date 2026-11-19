Extension { #name : #Integer }

{ #category : #'*Shapes' }
Integer >> isSquare [
	"Whether the receiver is the square of an integer: 9 isSquare, 8 isSquare not."
	| var root |
	self < 0 ifTrue: [ ^ false ].
	root := 0.
	[ root * root < self ] whileTrue: [ root := root + 1 ].
	^ root * root = self
]
