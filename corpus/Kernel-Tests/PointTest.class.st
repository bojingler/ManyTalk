"Point (slice WS-L1a; decision 7 of the library audit): a value of two coordinates made by
Number >> @, equal and hashed by the descriptor (§1.4, §1.7), with coordinate-wise arithmetic,
dist: and the printString 3@4."
Class {
	#name : #PointTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
PointTest >> testCreationAndAccess [
	| point |
	point := 3 @ 4.
	self assert: Point equals: point class.
	self assert: 3 equals: point x.
	self assert: 4 equals: point y.
	self assert: point equals: (Point x: 3 y: 4).
	self assert: point isReadOnly
]

{ #category : #tests }
PointTest >> testEqualityAndHashAreByValue [
	self assert: (3 @ 4) equals: (3 @ 4).
	self assert: (3 @ 4) equals: (3.0 @ 4.0).
	self assert: (3 @ 4) hash equals: (3.0 @ 4.0) hash.
	self deny: (3 @ 4) = (4 @ 3).
	self deny: (3 @ 4) = 3.
	self assert: 1 equals: (Set new add: 1 @ 2; add: 1 @ 2; yourself) size
]

{ #category : #tests }
PointTest >> testArithmetic [
	self assert: (4 @ 6) equals: (1 @ 2) + (3 @ 4).
	self assert: (2 @ 3) equals: (1 @ 2) + 1.
	self assert: (-2 @ -2) equals: (1 @ 2) - (3 @ 4).
	self assert: (0 @ 1) equals: (1 @ 2) - 1.
	self assert: (3 @ 8) equals: (1 @ 2) * (3 @ 4).
	self assert: (2 @ 4) equals: (1 @ 2) * 2.
	self assert: ((1/3) @ (1/2)) equals: (1 @ 2) / (3 @ 4).
	self assert: (0.5 @ 1) equals: (1 @ 2) / 2.0
]

{ #category : #tests }
PointTest >> testDistance [
	self assert: 5.0 equals: ((0 @ 0) dist: (3 @ 4)).
	self assert: 0.0 equals: ((1 @ 1) dist: (1 @ 1))
]

{ #category : #tests }
PointTest >> testPrinting [
	self assert: '3@4' equals: (3 @ 4) printString.
	self assert: '1.5@(1/2)' equals: (1.5 @ (1/2)) printString.
	self assert: '3@ -4' equals: (3 @ -4) printString
]
