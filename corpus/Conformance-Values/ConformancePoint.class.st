"Fixture: a two-field declarative value (x, y) with the default equality key. ConformanceTwin
declares the same fields independently; the two classes must never compare equal (F-34.3-047)."
Class {
	#name : #ConformancePoint,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformancePoint class >> x: ax y: ay [
	^ self basicNew setX: ax y: ay; complete
]

{ #category : #initialization }
ConformancePoint >> setX: ax y: ay [
	x := ax.
	y := ay
]

{ #category : #accessing }
ConformancePoint >> x [
	^ x
]

{ #category : #accessing }
ConformancePoint >> y [
	^ y
]
