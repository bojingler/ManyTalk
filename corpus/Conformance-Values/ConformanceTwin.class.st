"Fixture: a value class with exactly the fields of ConformancePoint, declared independently; its
nominal domain is fresh, so equal field contents never make a twin equal to a point (§1.7.2)."
Class {
	#name : #ConformanceTwin,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceTwin class >> x: ax y: ay [
	^ self basicNew setX: ax y: ay; complete
]

{ #category : #initialization }
ConformanceTwin >> setX: ax y: ay [
	x := ax.
	y := ay
]
